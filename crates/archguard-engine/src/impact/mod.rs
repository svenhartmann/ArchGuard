//! Cross-layer impact analysis engine (ADR 0028).
pub mod correlate_data;
pub mod correlate_service;
pub mod correlate_ui_test;
pub mod graph_builder;
pub mod project_set;
pub mod target;
pub mod traverse;

#[cfg(test)]
mod correlate_data_tests;
#[cfg(test)]
mod correlate_service_tests;
#[cfg(test)]
mod project_set_tests;
#[cfg(test)]
mod target_tests;
#[cfg(test)]
mod traverse_tests;

pub use correlate_data::{DataCodeDomainInput, correlate_data_code_domain};
pub use correlate_service::{ServiceContractInput, correlate_service_contract_event};
pub use correlate_ui_test::{UiTestInput, correlate_ui_and_tests};
pub use graph_builder::{GraphEdge, GraphNode, ImpactGraph};
pub use project_set::{
    analyze_impact, analyze_impact_set, analyze_impact_set_file, link_cross_project,
};
pub use target::{
    ImpactOptions, ResolvedSeed, SeedResolution, TargetUniverse, resolve_git_diff_seeds,
    resolve_targets,
};
pub use traverse::{
    IMPACT_LIMITATIONS, RequiredAnalyzers, TraverseParams, compute_revision, traverse_impact,
};
