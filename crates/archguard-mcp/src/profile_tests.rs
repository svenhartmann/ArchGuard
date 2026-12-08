//! Tests for compact MCP profile, `inspect` tool, and `development_guide`.

use std::collections::BTreeSet;
use std::path::PathBuf;

use rmcp::ServerHandler;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{ErrorCode, ListToolsResult};
use serde_json::Value;

use crate::development_tools::DevelopmentGuideParams;
use crate::inspect_tools::InspectParams;
use crate::profile::{COMPACT_TOOL_NAMES, McpProfile};
use crate::server::ArchguardTools;
use crate::tools;

fn cyclic_fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("src/app")).unwrap();
    std::fs::create_dir_all(dir.path().join("src/lib")).unwrap();
    std::fs::write(
        dir.path().join("src/app/one.ts"),
        "import { two } from '../lib/two';\nexport const one = () => two();\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("src/lib/two.ts"),
        "import { one } from '../app/one';\nexport const two = () => one();\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("archguard.toml"),
        "derive_layers = false\n[project]\nsource_roots = ['src']\nlanguages = ['ts']\n[modules]\ndepth = 0\n",
    )
    .unwrap();
    dir
}

async fn call_inspect(
    handler: &ArchguardTools,
    p: InspectParams,
) -> Result<Value, rmcp::ErrorData> {
    let text = handler.inspect(Parameters(p)).await?;
    assert!(text.len() <= tools::MAX_RESPONSE_BYTES);
    Ok(serde_json::from_str(&text).unwrap())
}

#[test]
fn compact_profile_reduces_tool_schema_bytes() {
    let full_list = ListToolsResult::with_all_items(ArchguardTools::full_router().list_all());
    let compact_list = ListToolsResult::with_all_items(ArchguardTools::compact_router().list_all());
    let full_bytes = serde_json::to_vec(&full_list).unwrap().len();
    let compact_bytes = serde_json::to_vec(&compact_list).unwrap().len();
    assert!(
        compact_bytes <= 10 * 1024,
        "compact ListToolsResult must be <= 10 KiB, got {compact_bytes} bytes"
    );
    assert!(
        compact_bytes * 4 <= full_bytes,
        "compact ({compact_bytes} B) must be >= 75% smaller than full ({full_bytes} B)"
    );
    let names: BTreeSet<&str> = compact_list.tools.iter().map(|t| t.name.as_ref()).collect();
    let expected: BTreeSet<&str> = COMPACT_TOOL_NAMES.iter().copied().collect();
    assert_eq!(names, expected);
}

#[test]
fn compact_handler_hides_full_only_tools_and_keeps_full_as_superset() {
    let compact = ArchguardTools::with_profile(PathBuf::from("."), McpProfile::Compact);
    let full = ArchguardTools::new(PathBuf::from("."));
    assert_eq!(full.profile(), McpProfile::Full);
    assert_eq!(compact.profile(), McpProfile::Compact);
    for hidden in ["sbom", "dsm", "cycles_list", "architecture_world", "scan"] {
        assert!(
            compact.get_tool(hidden).is_none(),
            "compact must hide `{hidden}`"
        );
        assert!(
            full.get_tool(hidden).is_some(),
            "full must expose `{hidden}`"
        );
    }
    for kept in COMPACT_TOOL_NAMES {
        assert!(compact.get_tool(kept).is_some(), "compact missing `{kept}`");
        assert!(full.get_tool(kept).is_some(), "full missing `{kept}`");
    }
}

#[tokio::test]
async fn development_guide_in_compact_mode_only_names_compact_tools() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("src")).unwrap();
    std::fs::write(dir.path().join("src/a.ts"), "export const a = 1;\n").unwrap();
    let handler = ArchguardTools::with_profile(dir.path().to_path_buf(), McpProfile::Compact);
    let mut offset = 0;
    let mut saw_specialized = false;
    loop {
        let reply = handler
            .development_guide(Parameters(DevelopmentGuideParams {
                page: crate::engineering_tools::EngineeringParams {
                    offset: Some(offset),
                    limit: Some(20),
                    ..Default::default()
                },
                ..Default::default()
            }))
            .await
            .unwrap();
        assert!(reply.len() <= tools::MAX_RESPONSE_BYTES);
        let value: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(value["metadata"]["profile"], "compact");
        for step in value["metadata"]["workflow"].as_array().unwrap() {
            let name = step["tool"].as_str().unwrap();
            assert!(handler.get_tool(name).is_some(), "workflow tool `{name}`");
        }
        for row in value["items"].as_array().unwrap() {
            for tool in row["tools"].as_array().unwrap() {
                let name = tool["name"].as_str().unwrap();
                assert!(handler.get_tool(name).is_some(), "route tool `{name}`");
            }
            if row["note"]
                .as_str()
                .is_some_and(|n| n.contains("--profile full"))
            {
                saw_specialized = true;
            }
        }
        match value["next_offset"].as_u64() {
            Some(next) => offset = next as usize,
            None => break,
        }
    }
    assert!(
        saw_specialized,
        "specialized views should point to --profile full"
    );
}

#[tokio::test]
async fn inspect_validates_unknown_kind_and_missing_required_params() {
    let dir = cyclic_fixture();
    let handler = ArchguardTools::new(dir.path().to_path_buf());
    for params in [
        InspectParams {
            kind: "bogus".into(),
            ..Default::default()
        },
        InspectParams {
            kind: "finding".into(),
            ..Default::default()
        },
        InspectParams {
            kind: "cycle".into(),
            ..Default::default()
        },
        InspectParams {
            kind: "cuts".into(),
            ..Default::default()
        },
        InspectParams {
            kind: "edge".into(),
            from: Some("app".into()),
            ..Default::default()
        },
        InspectParams {
            kind: "module".into(),
            ..Default::default()
        },
    ] {
        let err = handler.inspect(Parameters(params)).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::INVALID_PARAMS);
    }
}

#[tokio::test]
async fn inspect_dispatches_findings_cycles_and_graph_kinds() {
    let dir = cyclic_fixture();
    let handler = ArchguardTools::new(dir.path().to_path_buf());
    let findings = call_inspect(
        &handler,
        InspectParams {
            kind: "findings".into(),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let finding_id = findings["items"][0]["id"].as_str().unwrap().to_string();
    let finding = call_inspect(
        &handler,
        InspectParams {
            kind: "finding".into(),
            id: Some(finding_id.clone()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(finding["metadata"]["finding_id"], finding_id);
    let cycle = call_inspect(
        &handler,
        InspectParams {
            kind: "cycle".into(),
            id: Some("scc-1".into()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(cycle["id"], "scc-1");
    let cuts = call_inspect(
        &handler,
        InspectParams {
            kind: "cuts".into(),
            id: Some("scc-1".into()),
            plans: Some(true),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(cuts["cycle_id"], "scc-1");
    assert!(cuts["plans"]["plans"].is_array());
    let edge = call_inspect(
        &handler,
        InspectParams {
            kind: "edge".into(),
            from: Some("app".into()),
            to: Some("lib".into()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(edge["from"], "app");
    let module = call_inspect(
        &handler,
        InspectParams {
            kind: "module".into(),
            module: Some("app".into()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(module["module"], "app");
}

#[tokio::test]
async fn inspect_dispatches_context_semantic_and_services_kinds() {
    let dir = cyclic_fixture();
    let handler = ArchguardTools::new(dir.path().to_path_buf());
    let ctx = call_inspect(
        &handler,
        InspectParams {
            kind: "context".into(),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(ctx["schema_version"], 1);
    let sem = call_inspect(
        &handler,
        InspectParams {
            kind: "semantic".into(),
            semantic_kind: Some("classes".into()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(sem["kind"], "classes");
    let svc = call_inspect(
        &handler,
        InspectParams {
            kind: "services".into(),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(svc["totals"]["services"].is_number());
}
