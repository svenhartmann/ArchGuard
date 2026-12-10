//! Fail-first tests for Ticket 12: deep-analysis MCP tools, `config_view`, and `check`.

use std::path::Path;

use rmcp::ServerHandler;
use rmcp::handler::server::wrapper::Parameters;
use serde_json::Value;
use tempfile::TempDir;

use crate::incremental_tools::CheckParams;
use crate::profile::McpProfile;
use crate::server::ArchguardTools;
use crate::tools::{self, MAX_RESPONSE_BYTES};

fn write_deep_config_fixture() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("src/app")).unwrap();
    std::fs::write(
        dir.path().join("src/app/main.ts"),
        "export function main(): number { return 1; }\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("archguard.toml"),
        r#"derive_layers = false
[project]
source_roots = ["src"]
languages = ["ts"]

[store]
rich_sync = true

[review.hotspot_thresholds]
critical = 85.0
high = 65.0
medium = 45.0
low = 25.0
min_lines = 100

[services]
shared_libraries = ["core-sdk"]
[services.module_mappings]
"*.Shared" = "platform"

[[rules.cypher]]
id = "no-root-modules"
severity = "error"
message = "Cypher rule found a matching module"
query = "MATCH (m:module) RETURN m.name AS module"
on_unmeasured = "report"
"#,
    )
    .unwrap();
    dir
}

fn write_service_self_call_fixture() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("orders")).unwrap();
    std::fs::write(
        dir.path().join("orders/go.mod"),
        "module example.com/orders\n\ngo 1.22\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("orders/main.go"),
        "package main\n\nimport \"net/http\"\n\nfunc selfPing(c *http.Client) {\n\treq, _ := http.NewRequest(\"GET\", \"http://orders:8080/internal\", nil)\n\tc.Do(req)\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("compose.yaml"),
        "services:\n  orders:\n    build: ./orders\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("archguard.toml"),
        r#"derive_layers = false
[project]
source_roots = ["orders"]
languages = ["go"]
[rules]
deny_cycles = "off"
[[rules.custom]]
id = "no-self-calls"
kind = "forbid_service_self_call"
severity = "error"
message = "Service must not call itself over HTTP"
"#,
    )
    .unwrap();
    dir
}

fn assert_bounded_json(text: &str) -> Value {
    assert!(
        text.len() <= MAX_RESPONSE_BYTES,
        "response exceeded {MAX_RESPONSE_BYTES} bytes: {}",
        text.len()
    );
    serde_json::from_str(text).expect("valid JSON")
}

#[test]
fn full_profile_registers_deep_analysis_tools_and_compact_hides_them() {
    let full_tools = ArchguardTools::full_router().list_all();
    let compact = ArchguardTools::with_profile(Path::new(".").to_path_buf(), McpProfile::Compact);

    for (name, extra_prop) in [
        ("loop_depth", None),
        ("dead_code", Some("include_exported")),
        ("hotspot_profiles", Some("with_complexity")),
        ("service_coupling", None),
    ] {
        let tool = full_tools
            .iter()
            .find(|t| t.name == name)
            .unwrap_or_else(|| panic!("full profile missing `{name}`"));
        let schema = serde_json::to_value(&tool.input_schema).unwrap();
        for field in ["path", "offset", "limit"] {
            assert!(
                schema["properties"].get(field).is_some(),
                "{name} schema missing `{field}`"
            );
        }
        if let Some(prop) = extra_prop {
            assert!(
                schema["properties"].get(prop).is_some(),
                "{name} schema missing `{prop}`"
            );
        }
        assert!(
            compact.get_tool(name).is_none(),
            "compact profile must hide `{name}`"
        );
    }
}

#[tokio::test]
async fn config_view_exposes_cypher_hotspot_thresholds_services_and_rich_sync() {
    let dir = write_deep_config_fixture();
    let run = tools::analyze_run(dir.path(), None).unwrap();

    let all_val =
        tools::config_view_value(&run.file_graph, &run.report, &run.loaded, None).unwrap();
    let all = assert_bounded_json(&tools::guarded(&all_val).to_string());
    assert_eq!(all["provenance"]["rules"], "declared");
    assert_eq!(all["provenance"]["store"], "declared");
    assert_eq!(all["provenance"]["review"], "declared");
    assert_eq!(all["provenance"]["services"], "declared");
    assert_eq!(all["cypher_rules"][0]["id"], "no-root-modules");
    assert_eq!(all["cypher_rules"][0]["on_unmeasured"], "report");
    assert_eq!(all["store"]["rich_sync"], true);
    assert_eq!(all["hotspot_thresholds"]["critical"], 85.0);
    assert_eq!(all["hotspot_thresholds"]["min_lines"], 100);
    assert_eq!(
        all["services"]["shared_libraries"],
        serde_json::json!(["core-sdk"])
    );
    assert_eq!(all["services"]["module_mappings"]["*.Shared"], "platform");

    let svc_val =
        tools::config_view_value(&run.file_graph, &run.report, &run.loaded, Some("services"))
            .unwrap();
    let svc = assert_bounded_json(&tools::guarded(&svc_val).to_string());
    assert_eq!(
        svc["provenance"],
        serde_json::json!({"services": "declared"})
    );
    assert_eq!(
        svc["services"]["shared_libraries"],
        serde_json::json!(["core-sdk"])
    );
}

#[tokio::test]
async fn check_surfaces_cypher_and_service_self_call_findings() {
    let cypher_dir = write_deep_config_fixture();
    let cypher_handler = ArchguardTools::new(cypher_dir.path().to_path_buf());
    let cypher_text = cypher_handler
        .check(Parameters(CheckParams::default()))
        .await
        .unwrap();
    let cypher_val = assert_bounded_json(&cypher_text);
    let findings = cypher_val["findings"].as_array().unwrap();
    #[cfg(not(feature = "db"))]
    {
        assert_eq!(cypher_val["status"], "pass");
        assert!(
            findings
                .iter()
                .any(|f| f["id"] == "fitness-unmeasured:no-root-modules" && f["severity"] == "info"),
            "slim check must emit fitness-unmeasured info finding: {cypher_val}"
        );
    }
    #[cfg(feature = "db")]
    {
        assert_eq!(cypher_val["status"], "fail");
        assert!(
            findings.iter().any(|f| {
                f["id"]
                    .as_str()
                    .is_some_and(|id| id.starts_with("fitness:no-root-modules:"))
                    && f["severity"] == "error"
            }),
            "db check must emit evaluated cypher finding: {cypher_val}"
        );
    }

    let svc_dir = write_service_self_call_fixture();
    let svc_handler = ArchguardTools::new(svc_dir.path().to_path_buf());
    let svc_text = svc_handler
        .check(Parameters(CheckParams::default()))
        .await
        .unwrap();
    let svc_val = assert_bounded_json(&svc_text);
    assert_eq!(svc_val["status"], "fail");
    assert!(
        svc_val["findings"].as_array().unwrap().iter().any(|f| {
            f["id"]
                .as_str()
                .is_some_and(|id| id.starts_with("fitness:no-self-calls:"))
        }),
        "check must surface forbid_service_self_call finding: {svc_val}"
    );
}
