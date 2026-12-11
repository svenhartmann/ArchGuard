//! Unit and contract tests extracted from `lib.rs`.

#[cfg(test)]
mod split_contract_tests {
    use std::path::Path;

    use crate::profile::COMPACT_TOOL_NAMES;
    use crate::server::ArchguardTools;

    #[test]
    fn lib_rs_is_split_under_500_lines_with_extracted_modules() {
        let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let lib_rs = std::fs::read_to_string(src_dir.join("lib.rs")).expect("read lib.rs");
        let line_count = lib_rs.lines().count();
        assert!(
            line_count < 500,
            "crates/archguard-mcp/src/lib.rs has {line_count} lines; must be < 500 after hotspot split"
        );
        for module_file in [
            "base_params.rs",
            "base_tools.rs",
            "db_router.rs",
            "lib_tests.rs",
        ] {
            assert!(
                src_dir.join(module_file).is_file(),
                "expected extracted module crates/archguard-mcp/src/{module_file}"
            );
        }
        for required_decl in [
            "mod base_params;",
            "pub use base_params::*;",
            "mod base_tools;",
            "mod db_router;",
            "mod lib_tests;",
        ] {
            assert!(
                lib_rs.contains(required_decl),
                "lib.rs must declare `{required_decl}`"
            );
        }
        assert!(
            !lib_rs.contains("#[tool_router"),
            "tool_router blocks must be extracted out of lib.rs"
        );
        assert!(
            !lib_rs.contains("pub struct ScanParams"),
            "parameter structs must be extracted out of lib.rs into base_params.rs"
        );
    }

    #[test]
    fn extracted_routers_preserve_full_and_compact_tool_surfaces() {
        let full = ArchguardTools::full_router().list_all();
        let full_names: Vec<&str> = full.iter().map(|tool| tool.name.as_ref()).collect();
        let expected_full = if cfg!(feature = "db") { 64 } else { 63 };
        assert_eq!(full.len(), expected_full, "full tools: {full_names:?}");
        for expected in [
            "scan",
            "cycles_list",
            "cycle_get",
            "check",
            "metrics",
            "module_neighborhood",
            "edge_evidence",
            "suggest_cuts",
            "baseline_diff",
            "config_view",
            "graph_expand",
            "dsm",
            "simulate",
            "trend",
            "staged_architecture_diff",
            "development_guide",
            "architecture_atlas",
            "architecture_world",
            "hotspots",
            "co_change",
            "ownership",
            "performance",
            "service_topology",
            "change_context",
            "compare",
            "architecture_context",
            "architecture_document",
            "review_context",
            "architecture_patterns",
            "security_findings",
            "quality_findings",
            "workspace_context",
            "quality_metrics",
            "package_cohesion",
            "quality_history",
            "architecture_findings",
            "architecture_finding",
            "test_impact",
            "mutation_findings",
            "duplication_findings",
            "api_contracts",
            "test_coverage",
            "semantic_model",
        ] {
            assert!(
                full_names.contains(&expected),
                "full_router missing extracted tool `{expected}`"
            );
        }
        assert_eq!(full_names.contains(&"graph_query"), cfg!(feature = "db"));

        let compact = ArchguardTools::compact_router().list_all();
        let compact_names: Vec<&str> = compact.iter().map(|tool| tool.name.as_ref()).collect();
        assert_eq!(
            compact.len(),
            COMPACT_TOOL_NAMES.len(),
            "compact tools: {compact_names:?}"
        );
        for expected in COMPACT_TOOL_NAMES {
            assert!(
                compact_names.contains(expected),
                "compact_router missing `{expected}`"
            );
        }
    }
}
