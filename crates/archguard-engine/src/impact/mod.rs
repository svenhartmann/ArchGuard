//! Cross-layer impact analysis engine (ADR 0028).
pub mod correlate_data;
pub mod graph_builder;
pub mod target;

#[cfg(test)]
mod correlate_data_tests;
#[cfg(test)]
mod target_tests;

pub use correlate_data::{DataCodeDomainInput, correlate_data_code_domain};
pub use graph_builder::{GraphEdge, GraphNode, ImpactGraph};
pub use target::{
    ImpactOptions, ResolvedSeed, SeedResolution, TargetUniverse, resolve_git_diff_seeds,
    resolve_targets,
};
