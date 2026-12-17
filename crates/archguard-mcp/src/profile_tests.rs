//! Tests for compact MCP profile, `inspect` tool, and `development_guide`.

use std::collections::BTreeSet;
use std::path::PathBuf;

use rmcp::ServerHandler;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{ErrorCode, ListToolsResult};
use serde_json::Value;

use crate::brief_tools::{SimulateParams, VerifyBriefParams};
use crate::development_tools::DevelopmentGuideParams;
use crate::inspect_tools::InspectParams;
use crate::profile::{COMPACT_TOOL_NAMES, McpProfile};
use crate::server::ArchguardTools;
use crate::staged_tools::CompareParams;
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
    let reduction = 100.0 * (1.0 - (compact_bytes as f64 / full_bytes as f64));
    eprintln!(
        "MCP schema bytes: compact={compact_bytes} B ({} tools) vs full={full_bytes} B ({} tools), reduction={reduction:.1}%",
        compact_list.tools.len(),
        full_list.tools.len()
    );
    assert_eq!(compact_list.tools.len(), 10);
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
    assert!(
        names.contains("preflight"),
        "compact profile must include `preflight`"
    );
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
    let mut saw_validate_plan = false;
    let mut saw_preflight = false;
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
            if name == "validate_plan" {
                saw_validate_plan = true;
            }
            if name == "preflight" {
                saw_preflight = true;
            }
        }
        for row in value["items"].as_array().unwrap() {
            for tool in row["tools"].as_array().unwrap() {
                let name = tool["name"].as_str().unwrap();
                assert!(handler.get_tool(name).is_some(), "route tool `{name}`");
                if name == "validate_plan" {
                    saw_validate_plan = true;
                }
                if name == "preflight" {
                    saw_preflight = true;
                }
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
    assert!(
        saw_validate_plan,
        "compact development_guide must name validate_plan"
    );
    assert!(
        saw_preflight,
        "compact development_guide must name preflight"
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

#[tokio::test]
async fn inspect_dispatches_deep_analysis_kinds() {
    let dir = cyclic_fixture();
    let handler = ArchguardTools::with_profile(dir.path().to_path_buf(), McpProfile::Compact);
    for (kind, key) in [
        ("loops", "language_coverage"),
        ("dead_code", "language_coverage"),
        ("hotspot_profiles", "unmeasured_dimensions"),
        ("service_coupling", "attributed_shared_libraries"),
    ] {
        let val = call_inspect(
            &handler,
            InspectParams {
                kind: kind.into(),
                limit: Some(5),
                ..Default::default()
            },
        )
        .await
        .unwrap_or_else(|e| panic!("inspect kind `{kind}` failed: {e:?}"));
        assert!(
            val.get(key).is_some(),
            "kind `{kind}` missing `{key}`: {val}"
        );
        assert!(
            val["items"].is_array(),
            "kind `{kind}` missing items: {val}"
        );
    }
    let escaped = handler
        .inspect(Parameters(InspectParams {
            kind: "loops".into(),
            path: Some("../outside".into()),
            ..Default::default()
        }))
        .await
        .unwrap_err();
    assert_eq!(escaped.code, ErrorCode::INVALID_PARAMS);
}

#[tokio::test]
async fn simulate_keeps_simdelta_compat_and_paginates_json_brief() {
    let dir = cyclic_fixture();
    let handler = ArchguardTools::new(dir.path().to_path_buf());
    let cut = tools::SimOpWire::CutEdge {
        from: "lib".into(),
        to: "app".into(),
    };
    let delta: Value = serde_json::from_str(
        &handler
            .simulate(Parameters(SimulateParams {
                ops: vec![cut],
                ..Default::default()
            }))
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(delta["scc_count_before"], 1);
    assert_eq!(delta["scc_count_after"], 0);

    let (mut offset, mut rev, mut seen) = (0usize, String::new(), 0usize);
    loop {
        let p = SimulateParams {
            cycle_id: Some("scc-1".into()),
            brief: Some(true),
            brief_format: Some("json".into()),
            offset: Some(offset),
            limit: Some(2),
            expected_revision: (offset > 0).then(|| rev.clone()),
            ..Default::default()
        };
        let reply = handler.simulate(Parameters(p)).await.unwrap();
        assert!(reply.len() <= tools::MAX_RESPONSE_BYTES);
        let page: Value = serde_json::from_str(&reply).unwrap();
        if offset == 0 {
            rev = page["revision"].as_str().unwrap().into();
            assert!(
                !page["target_invariants"]["resolved_cycles"]
                    .as_array()
                    .unwrap()
                    .is_empty()
            );
        }
        seen += page["returned"].as_u64().unwrap() as usize;
        match page["next_offset"].as_u64() {
            Some(next) => offset = next as usize,
            None => {
                assert_eq!(seen, page["total"].as_u64().unwrap() as usize);
                break;
            }
        }
    }
    let err = handler
        .simulate(Parameters(SimulateParams {
            cycle_id: Some("scc-1".into()),
            brief: Some(true),
            offset: Some(1),
            ..Default::default()
        }))
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::INVALID_PARAMS);
}

#[tokio::test]
async fn simulate_paginates_markdown_brief_losslessly() {
    let dir = cyclic_fixture();
    let handler = ArchguardTools::new(dir.path().to_path_buf());
    let (mut offset, mut rev, mut combined) = (0usize, String::new(), String::new());
    loop {
        let p = SimulateParams {
            cycle_id: Some("scc-1".into()),
            brief: Some(true),
            brief_format: Some("md".into()),
            offset: Some(offset),
            limit: Some(180),
            expected_revision: (offset > 0).then(|| rev.clone()),
            ..Default::default()
        };
        let reply = handler.simulate(Parameters(p)).await.unwrap();
        assert!(reply.len() <= tools::MAX_RESPONSE_BYTES);
        let page: Value = serde_json::from_str(&reply).unwrap();
        if offset == 0 {
            rev = page["revision"].as_str().unwrap().into();
            assert!(page["target_invariants"].is_object());
        }
        combined.push_str(page["markdown"].as_str().unwrap());
        match page["next_offset"].as_u64() {
            Some(next) => offset = next as usize,
            None => break,
        }
    }
    assert!(combined.contains("# Refactoring Brief:"));
    assert!(combined.contains("archguard verify-brief"));
}

#[tokio::test]
async fn verify_brief_rejects_invalid_args_and_f02_escapes() {
    let base = tempfile::tempdir().unwrap();
    let (root, outside) = (base.path().join("root"), base.path().join("outside"));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("secret.json"), "{}").unwrap();
    let handler = ArchguardTools::with_profile(root.clone(), McpProfile::Compact);

    let neither = handler
        .verify_brief(Parameters(VerifyBriefParams::default()))
        .await
        .unwrap_err();
    assert_eq!(neither.code, ErrorCode::INVALID_PARAMS);
    let both = handler
        .verify_brief(Parameters(VerifyBriefParams {
            brief_path: Some("brief.json".into()),
            target_invariants: Some(serde_json::json!({})),
            ..Default::default()
        }))
        .await
        .unwrap_err();
    assert_eq!(both.code, ErrorCode::INVALID_PARAMS);
    let esc = handler
        .verify_brief(Parameters(VerifyBriefParams {
            brief_path: Some("../outside/secret.json".into()),
            ..Default::default()
        }))
        .await
        .unwrap_err();
    assert_eq!(esc.code, ErrorCode::INVALID_PARAMS);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(outside.join("secret.json"), root.join("link.json")).unwrap();
        let sym = handler
            .verify_brief(Parameters(VerifyBriefParams {
                brief_path: Some("link.json".into()),
                ..Default::default()
            }))
            .await
            .unwrap_err();
        assert_eq!(sym.code, ErrorCode::INVALID_PARAMS);
    }
}

#[tokio::test]
async fn verify_brief_verifies_brief_path_and_inline_invariants() {
    let dir = cyclic_fixture();
    let handler = ArchguardTools::with_profile(dir.path().to_path_buf(), McpProfile::Compact);
    let cut = tools::SimOpWire::CutEdge {
        from: "lib".into(),
        to: "app".into(),
    };
    let sim: Value = serde_json::from_str(
        &handler
            .simulate(Parameters(SimulateParams {
                ops: vec![cut],
                brief: Some(true),
                ..Default::default()
            }))
            .await
            .unwrap(),
    )
    .unwrap();
    let inv = sim["target_invariants"].clone();

    let run = tools::analyze_run(dir.path(), None).unwrap();
    let brief = archguard_engine::build_project_brief(
        &run.root,
        &run.loaded,
        &run.file_graph,
        &[archguard_engine::analysis::SimOp::CutEdge {
            from: "lib".into(),
            to: "app".into(),
        }],
        None,
    )
    .unwrap();
    std::fs::write(
        dir.path().join("brief.json"),
        serde_json::to_string(&brief).unwrap(),
    )
    .unwrap();

    let before: Value = serde_json::from_str(
        &handler
            .verify_brief(Parameters(VerifyBriefParams {
                target_invariants: Some(inv.clone()),
                view_depth: Some(0),
                ..Default::default()
            }))
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(before["status"], "fail");

    std::fs::write(
        dir.path().join("src/lib/two.ts"),
        "export const two = () => 2;\n",
    )
    .unwrap();
    let after_file_text = handler
        .verify_brief(Parameters(VerifyBriefParams {
            brief_path: Some("brief.json".into()),
            ..Default::default()
        }))
        .await
        .unwrap();
    assert!(after_file_text.len() <= tools::MAX_RESPONSE_BYTES);
    assert_eq!(
        serde_json::from_str::<Value>(&after_file_text).unwrap()["status"],
        "pass"
    );
    let after_inline_text = handler
        .verify_brief(Parameters(VerifyBriefParams {
            target_invariants: Some(inv),
            view_depth: Some(0),
            ..Default::default()
        }))
        .await
        .unwrap();
    assert!(after_inline_text.len() <= tools::MAX_RESPONSE_BYTES);
    assert_eq!(
        serde_json::from_str::<Value>(&after_inline_text).unwrap()["status"],
        "pass"
    );
}

fn git_in(dir: &std::path::Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@e.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?}");
}

#[tokio::test]
async fn compare_supports_staged_index_and_rejects_target_with_staged() {
    let dir = cyclic_fixture();
    std::fs::write(
        dir.path().join("src/lib/two.ts"),
        "export const two = () => 2;\n",
    )
    .unwrap();
    git_in(dir.path(), &["init", "--quiet", "--template="]);
    git_in(dir.path(), &["add", "src", "archguard.toml"]);
    git_in(dir.path(), &["commit", "--quiet", "-m", "clean base"]);
    std::fs::write(
        dir.path().join("src/lib/two.ts"),
        "import { one } from '../app/one';\nexport const two = () => one();\n",
    )
    .unwrap();
    git_in(dir.path(), &["add", "src/lib/two.ts"]);

    let handler = ArchguardTools::with_profile(dir.path().to_path_buf(), McpProfile::Compact);
    let base_params = CompareParams {
        path: None,
        base: "HEAD".into(),
        target: Some("HEAD".into()),
        staged: Some(true),
        query: None,
        offset: None,
        limit: None,
        expected_revision: None,
    };
    let conflict = handler
        .compare(Parameters(base_params.clone()))
        .await
        .unwrap_err();
    assert_eq!(conflict.code, ErrorCode::INVALID_PARAMS);

    let text = handler
        .compare(Parameters(CompareParams {
            target: None,
            ..base_params
        }))
        .await
        .unwrap();
    assert!(text.len() <= tools::MAX_RESPONSE_BYTES);
    let value: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["metadata"]["target"], "index");
    assert!(value["metadata"]["new_findings"].as_u64().unwrap() >= 1);
    assert!(
        value["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["kind"] == "new_finding" && row["finding_kind"] == "cycle"),
        "{value}"
    );
}

#[tokio::test]
async fn check_with_changed_detects_new_cycle_and_enforces_root_confinement() {
    let dir = cyclic_fixture();
    std::fs::write(
        dir.path().join("src/lib/two.ts"),
        "export const two = () => 2;\n",
    )
    .unwrap();
    let handler = ArchguardTools::with_profile(dir.path().to_path_buf(), McpProfile::Compact);

    // Warm cache via normal check.
    let clean: Value = serde_json::from_str(
        &handler
            .check(Parameters(crate::incremental_tools::CheckParams::default()))
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(clean["status"], "pass");

    // Reject path escaping server root (F02).
    let escaped = handler
        .check(Parameters(crate::incremental_tools::CheckParams {
            changed: Some(vec!["../outside.ts".into()]),
            ..Default::default()
        }))
        .await
        .unwrap_err();
    assert_eq!(escaped.code, ErrorCode::INVALID_PARAMS);

    // Introduce cycle and check incrementally.
    std::fs::write(
        dir.path().join("src/lib/two.ts"),
        "import { one } from '../app/one';\nexport const two = () => one();\n",
    )
    .unwrap();
    let text = handler
        .check(Parameters(crate::incremental_tools::CheckParams {
            changed: Some(vec!["src/lib/two.ts".into()]),
            ..Default::default()
        }))
        .await
        .unwrap();
    assert!(text.len() <= tools::MAX_RESPONSE_BYTES);
    let value: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["status"], "fail");
    assert_eq!(value["scope"], "incremental_imports_only");
    assert_eq!(value["semantic_status"], "skipped_fast_hook");
    assert!(value["counts"]["new"].as_u64().unwrap() >= 1);
}

#[tokio::test]
async fn development_guide_project_scope_matches_tool_path_schema() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("src")).unwrap();
    std::fs::write(dir.path().join("src/a.ts"), "export const a = 1;\n").unwrap();
    let schemas: std::collections::HashMap<String, bool> = ArchguardTools::full_router()
        .list_all()
        .into_iter()
        .map(|t| {
            let has_path = t
                .input_schema
                .get("properties")
                .and_then(Value::as_object)
                .is_some_and(|p| p.contains_key("path"));
            (t.name.into_owned(), has_path)
        })
        .collect();
    for profile in [McpProfile::Full, McpProfile::Compact] {
        let handler = ArchguardTools::with_profile(dir.path().to_path_buf(), profile);
        let mut offset = 0;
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
            let value: Value = serde_json::from_str(&reply).unwrap();
            let routes = value["items"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|row| row["tools"].as_array().unwrap());
            for route in routes {
                let name = route["name"].as_str().unwrap();
                let has_path = *schemas
                    .get(name)
                    .unwrap_or_else(|| panic!("unknown {name}"));
                let scoped = route["project_scope"] == "selected_project";
                assert_eq!(
                    has_path, scoped,
                    "{profile:?} route `{name}` project_scope mismatch: {route}"
                );
            }
            match value["next_offset"].as_u64() {
                Some(next) => offset = next as usize,
                None => break,
            }
        }
    }
}

#[cfg(test)]
mod preflight_profile_tests {
    use std::path::PathBuf;

    use rmcp::ServerHandler;
    use rmcp::handler::server::wrapper::Parameters;
    use serde_json::Value;

    use crate::development_tools::DevelopmentGuideParams;
    use crate::profile::{COMPACT_TOOL_NAMES, McpProfile};
    use crate::server::ArchguardTools;

    #[test]
    fn preflight_is_registered_in_full_and_compact_with_expected_schema() {
        assert!(
            COMPACT_TOOL_NAMES.contains(&"preflight"),
            "COMPACT_TOOL_NAMES must include `preflight`"
        );
        for (label, tools) in [
            ("full", ArchguardTools::full_router().list_all()),
            ("compact", ArchguardTools::compact_router().list_all()),
        ] {
            let tool = tools
                .iter()
                .find(|t| t.name == "preflight")
                .unwrap_or_else(|| panic!("{label} router missing `preflight`"));
            let schema = serde_json::to_value(&tool.input_schema).unwrap();
            for field in ["path", "targets", "base", "staged", "max_bytes"] {
                assert!(
                    schema["properties"].get(field).is_some(),
                    "{label} `preflight` schema missing `{field}`: {schema}"
                );
            }
        }
        let compact = ArchguardTools::with_profile(PathBuf::from("."), McpProfile::Compact);
        let desc = compact
            .get_tool("preflight")
            .and_then(|t| t.description.map(|d| d.into_owned()))
            .expect("compact `preflight` tool must have a description");
        assert!(
            !desc.trim().is_empty() && desc.len() <= 300,
            "compact `preflight` description should be concise (<= 300 B), got {} B",
            desc.len()
        );
    }

    #[tokio::test]
    async fn development_guide_recommends_preflight_in_full_and_compact_profiles() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("src/a.ts"), "export const a = 1;\n").unwrap();
        for profile in [McpProfile::Full, McpProfile::Compact] {
            let handler = ArchguardTools::with_profile(dir.path().to_path_buf(), profile);
            let reply = handler
                .development_guide(Parameters(DevelopmentGuideParams::default()))
                .await
                .unwrap();
            let value: Value = serde_json::from_str(&reply).unwrap();
            let workflow = value["metadata"]["workflow"]
                .as_array()
                .expect("workflow array");
            assert!(
                workflow.iter().any(|step| step["tool"] == "preflight"),
                "{profile:?} development_guide workflow must recommend `preflight`: {workflow:?}"
            );
        }
    }
}
