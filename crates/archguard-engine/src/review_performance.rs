//! Review-level performance & Martin A/I zone entry points that combine
//! `review_sources`, `semantic_calls`, and `performance` (ADR 0026).
use std::path::Path;

use archguard_core::{ArchguardError, Config, Graph, PerformanceReport, ZoneStats};

/// The review chain behind the structural performance report: review
/// sources, configured entry points, call analysis (runs compiler helpers
/// such as javac, hence expensive) and [`crate::performance::analyze_performance`].
pub fn review_performance(
    root: &Path,
    config: &Config,
    full: &Graph,
    view: &Graph,
) -> Result<PerformanceReport, ArchguardError> {
    let sources = crate::review_sources::collect_review_sources(
        root,
        config,
        full,
        &config.review.git_since,
    )?;
    let ids =
        archguard_analysis::match_review_entry_points(full, &sources, &config.review.entry_points)?;
    let calls = crate::semantic_calls::analyze_calls(root, config);
    crate::performance::analyze_performance(root, config, full, view, &sources, &calls, &ids)
}

/// Opt-in zone measurement for consumers whose pipeline KPI block leaves
/// `zones` unmeasured: [`review_performance`] then [`crate::performance::review_zones`].
pub fn measure_review_zones(
    root: &Path,
    config: &Config,
    full: &Graph,
    view: &Graph,
) -> Result<Option<ZoneStats>, ArchguardError> {
    Ok(crate::performance::review_zones(
        view,
        &review_performance(root, config, full, view)?,
    ))
}
