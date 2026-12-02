//! `archguard-engine` — L2: loads the config, orchestrates the
//! extract → analyze → report pipeline and caches the graph. Lands in T21–T23.
//!
//! Synchronous by design: async lives only in `archguard-mcp`.

mod atlas;
mod world;
pub use atlas::{ArchitectureAtlas, AtlasArea, AtlasConnection, architecture_atlas};
pub use world::{ArchitectureWorld, WorldCoverage, WorldEntity, architecture_world};
mod api_contracts;
mod arc42;
pub mod arc42_data;
pub mod arc42_file;
mod architecture;
mod cache;
mod change_context;
mod change_context_graph;
mod check_gate;
mod class_cohesion;
mod code_metrics;
mod graphql;
mod graphql_changes;
mod graphql_contracts;
mod graphql_model;
mod graphql_scan;
mod knowledge_metrics;
mod measurement_runs;
pub use code_metrics::{
    ClassMetrics, CodeMetricsReport, CountMetric, HalsteadMetrics, MethodMetrics, code_metrics,
};
pub use knowledge_metrics::{Contributor, KnowledgeMetric, KnowledgeReport, knowledge_metrics};
pub use measurement_runs::{
    MeasurementGroup, MeasurementReport, MeasurementRun, import_measurement_runs,
    read_measurement_runs,
};
mod co_change;
mod cohesion;
pub use class_cohesion::class_cohesion;
mod comparison;
mod git_cmd;
mod staged;
pub use staged::{
    CANCELLED, GitBranch, GitBranches, compare_branches, compare_branches_cancellable,
    compare_staged, compare_staged_cancellable, list_git_branches,
};
mod arc42_context;
mod call_skips;
mod compiler_sandbox;
mod compiler_trust;
mod config;
mod coverage_review;
mod csharp_calls;
mod dep_inventory;
mod duplicates;
mod effective;
mod evaluation;
mod lockfiles;
mod sbom;
mod yaml_guarded;
pub use evaluation::{
    DEFAULT_ASSESSMENT_PATH, EvaluatedFinding, Evaluation, MatchedExpectation, MissedExpectation,
    Ratio, assessment_template, evaluate, evaluate_project, finding_id, init_assessment,
    parse_assessment,
};
mod evidence_import;
mod go_calls;
mod go_sources;
mod java_calls;
mod kpi_payload;
mod mutation_report;
mod ownership;
mod parallel;
mod patterns;
mod performance;
mod php_calls;
mod pipeline;
mod project_files;
mod project_set;
mod python_calls;
mod quality_findings;
mod quality_gate;
mod quality_goals;
mod quality_history;
mod reference_paths;
mod review_decision_doc;
mod review_markdown;
mod review_metrics;
mod review_register;
mod review_session;
mod review_sources;
mod risk_gap;
mod runtime_traces;
mod rust_calls;
mod rust_scip;
mod rust_types;
mod security;
mod security_config;
pub mod self_trace;
mod swift_sources;
// Declared here, not in their modules: a test file that imports its parent
// back would close a file cycle.
#[cfg(test)]
mod arc42_file_tests;
pub mod domain_chain;
pub mod domain_model;
pub use archguard_flow_common::extract_ctx;
#[cfg(test)]
mod manifest_render_tests;
#[cfg(test)]
mod rust_imports_tests;
#[cfg(test)]
mod rust_types_tests;
#[cfg(test)]
mod security_config_tests;
#[cfg(test)]
mod security_tests;
mod semantic_calls;
mod semantic_crates;
mod semantic_graph;
mod service_flows;
mod service_projects;
mod services;
mod share_report;
mod snapshot;
mod structurizr;
mod target_architecture;
#[cfg(test)]
#[path = "../tests/support/test_clock.rs"]
mod test_clock;
mod test_coverage;
mod test_evidence;
mod trace_sequences;
mod typescript_calls;
pub mod ui_flow;
pub mod ui_flow_replay;
pub mod ui_flow_roles;
#[cfg(test)]
mod ui_flow_roles_tests;
pub mod ui_flow_service;
pub(crate) mod ui_flow_service_cs;
#[cfg(test)]
mod ui_flow_service_cs_tests;
#[cfg(test)]
mod ui_flow_service_tests;
pub mod view_conventions;
mod workspace;
mod workspace_sources;

pub use api_contracts::{
    ApiChange, ApiContract, ApiContractReport, ApiOperation, ApiUsage, api_contracts_fingerprint,
    import_api_contract, read_api_contracts,
};
pub use arc42::{arc42_document, arc42_from_evidence};
/// Source-root stripping, as module names spell project paths (ADR 0010).
pub use archguard_extract::strip_root;
pub use archguard_search::{
    ChainRef, SearchAnalysisPart, SearchAnalysisUse, SearchAnalysisUser, SearchAnalyzerDifference,
    SearchEdge, SearchFieldRole, SearchGraph, SearchNode, is_detail_gap, is_elasticsearch_gap,
    search_analysis_parts, search_analysis_users, search_analyzer_difference,
    search_artifact_covers, search_builtin, search_field_analyzers, search_field_depth,
    search_field_role, search_graph, short_scope,
};
pub use architecture::architecture_context;
pub use cache::{
    fingerprint, load_graph_if_fresh, save_graph, source_content_fingerprint, source_fingerprint,
    source_stamp,
};
pub use change_context::{ChangeContext, ChangeContextOptions, build_change_context};
pub use check_gate::{
    ViewNotes, accepted_by_baseline, accepted_by_note, apply_convention_baseline,
    baseline_convention_ids, check_gate_findings, check_gate_findings_in, empty_analysis_error,
    gate_fails, note_value, note_word, noted_gaps, noted_gaps_value, read_baseline,
    read_repo_baseline, review_gate_findings, view_notes,
};
pub use co_change::{CoChangeFile, CoChangeOptions, CoChangePair, CoChangeReport, co_change};
pub use cohesion::{
    CohesionBoundary, CohesionGroup, CohesionPackage, CohesionReport, analyze_cohesion,
};
pub use comparison::{Comparison, compare_to_ref};
pub use config::{DEFAULT_CONFIG_PATH, LoadedConfig, default_config_string, load_config};
pub use coverage_review::{CoverageReview, CoverageReviewFile, test_coverage_review};
pub use csharp_calls::analyze_csharp_calls;
pub use dep_inventory::{DependencyInventory, ExternalDependency, dependency_inventory};
pub use duplicates::{
    DuplicateGroup, DuplicateOccurrence, DuplicateScanOptions, DuplicationReport,
    duplication_fingerprint, import_duplicates, read_duplicates, scan_duplicates,
};
pub use effective::{
    AnalysisRun, analyze, analyze_cached, analyze_effective, analyze_run, analyze_run_quiet,
    derive_project_hints, effective_config_string,
};
pub use graphql_contracts::save_graphql_baseline;
pub use graphql_model::{
    GraphqlArgument, GraphqlChange, GraphqlContract, GraphqlField, GraphqlLink, GraphqlReport,
    GraphqlType, GraphqlUnresolved,
};
pub use java_calls::analyze_java_calls;
pub use kpi_payload::ReviewKpis;
pub use mutation_report::{
    MutationFile, MutationLocation, MutationPosition, MutationRecord, MutationReport,
    MutationSummary, import_mutations, mutation_fingerprint, read_mutations,
};
pub use ownership::{
    OwnerAssignment, OwnershipDependency, OwnershipReport, OwnershipStatus, analyze_ownership,
};
pub use patterns::{
    ArchitecturePatternReport, PatternAssessment, PatternEvidence, analyze_architecture_patterns,
    architecture_patterns, pattern_inputs_fingerprint,
};
pub use performance::{
    analyze_performance, measure_review_zones, review_performance, review_zones,
};
pub use pipeline::{Level, NamedGraph, SourceNames};
pub use project_files::write_project_file;
pub use project_set::{ProjectSet, read_project_set, resolve_project_dirs, write_project_set};
pub use quality_findings::{
    QualityFinding, QualityReport, import_quality_findings, quality_findings_fingerprint,
    read_quality_findings,
};
pub use quality_gate::{
    ChangedCodeCoverage, ChangedFileCoverage, QualityGateFinding, QualityGateMethod,
    QualityGateOptions, QualityGateReport, evaluate_quality_gate,
};
pub use quality_goals::quality_goal_assessment;
pub use quality_history::{
    ModuleQualityDelta, ModuleQualitySnapshot, QualityAnalyzerIdentity, QualityComparison,
    QualityHistoryEntry, QualityHistoryPoint, QualityHistoryReport, QualityMetricDelta,
    QualityModulePoint, QualitySnapshot, RecordedMetric, build_quality_snapshot,
    compare_quality_snapshots, quality_history_fingerprint, read_quality_history,
    record_quality_snapshot,
};
pub use reference_paths::source_reference_paths;
pub use review_decision_doc::review_decision_document;
pub use review_markdown::{markdown_cell, review_markdown};
pub use review_metrics::{ReviewMetrics, review_metrics};
pub use review_register::{
    LEGACY_DECISIONS_REL_PATH, REGISTER_REL_PATH, check_adr_gate, iso_from_unix, load_register,
    register_path, save_register, upsert_decision,
};
pub use review_session::{
    ReviewDecisionImport, ReviewFinding, ReviewReport, SavedReview, apply_review_decisions,
    generate_review, import_review_decisions, read_saved_review, review_session_fingerprint,
    save_review,
};
pub use review_sources::collect_review_sources;
pub use risk_gap::risk_coverage_gaps;
pub use runtime_traces::runtime_profile;
pub use rust_scip::background::index_rust_in_background;
pub use sbom::{Sbom, SbomComponent, SbomManifest, license_findings, purl, sbom, to_cyclonedx};
pub use security::{
    ConfigurationFinding, SecurityFinding, SecurityReport, SecurityScanOptions, SecurityTarget,
    read_security, scan_security, security_fingerprint,
};
pub use semantic_calls::{analyze_calls, semantic_fingerprints};
pub use services::{analyze_service_set, analyze_services};
pub use share_report::share_report;
pub use snapshot::{
    Snapshot, SnapshotRow, latest_snapshot, read_snapshots, read_trend, snapshot_record,
    write_snapshot,
};
pub use snapshot::{snapshot_scope, write_snapshot_with_scope};
pub use structurizr::{c4_service, structurizr_workspace};
pub use target_architecture::analyze_target_architecture;
pub use test_coverage::{
    CoverageCounter, CoverageLine, TestCoverageFile, TestCoverageReport, import_test_coverage,
    read_test_coverage, test_coverage_fingerprint,
};
pub use test_evidence::{
    TestCaseEvidence, TestEvidenceReport, TestImpactMatch, TestImpactReport, TestSourceMapping,
    import_test_evidence, read_test_evidence, test_evidence_fingerprint, test_impact,
};
pub use typescript_calls::analyze_typescript_calls;
pub use workspace::{analyze_workspace, analyze_workspace_with_topology};
pub use workspace_sources::{
    WorkspaceImpactedTest, WorkspaceProjectCoverage, WorkspaceSourceFile, WorkspaceSourceReport,
    WorkspaceTestEvidence, WorkspaceTestImpact, WorkspaceTestMapping, analyze_workspace_sources,
    workspace_sources_fingerprint, workspace_test_impact,
};

/// Facade for L3 consumers, mirroring [`core`] for the baseline types
/// ([`archguard_analysis::Baseline`], [`archguard_analysis::cycle_hash`]) the
/// CLI's `check --baseline` and `baseline write|diff` need (Kap. 9).
pub use archguard_analysis as analysis;
/// Facade for L3 consumers (Kap. 3.2: CLI→ENG and MCP→ENG are the only
/// edges into the lower layers): lets `archguard-cli`/`archguard-mcp` name
/// [`archguard_core`] types without a direct dependency.
pub use archguard_core as core;
/// Facade for L3 consumers, mirroring [`core`] for the renderers.
pub use archguard_report as report;
/// Facade for L3 consumers, mirroring [`core`] for the graph-DB mirror
/// ([`archguard_store::QueryResult`],
/// [`archguard_store::sanitize_query`] and — behind the `db` feature —
/// [`archguard_store::LadybugStore`]) the CLI's `db sync|query` and the MCP's
/// `graph_query` need (Kap. 8/9, T33).
pub use archguard_store as store;
pub use compiler_trust::trust_project_compiler;

/// Placeholder kept from the crate skeleton; [`analyze`] is the real API.
pub fn placeholder() -> &'static str {
    "archguard-engine"
}

#[cfg(test)]
mod tests {
    use super::placeholder;

    #[test]
    fn placeholder_returns_crate_name() {
        assert_eq!(placeholder(), "archguard-engine");
    }
}
