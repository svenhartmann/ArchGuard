//! Cross-layer impact analysis engine (ADR 0028).
pub mod target;

#[cfg(test)]
mod target_tests;

pub use target::{
    ImpactOptions, ResolvedSeed, SeedResolution, TargetUniverse, resolve_git_diff_seeds,
    resolve_targets,
};
