//! Deterministic multi-signal bounded-context clustering (ADR 0034).

pub(crate) mod louvain;
pub(crate) mod signals;

use archguard_core::ArchguardError;
use serde::{Deserialize, Serialize};

pub use signals::{
    CLUSTERING_DEFINITION, CLUSTERING_KIND, CLUSTERING_SCHEMA_VERSION, ClusteringConfig,
    ClusteringInput, CoChangePairWeight, CoChangeSignalInput, DEFAULT_EPISTEMIC_NOTE,
    DEFAULT_MAX_LEVELS, DEFAULT_MAX_LOCAL_SWEEPS, MAX_RESOLUTION, MIN_MODULARITY_GAIN,
    MIN_RESOLUTION, NodeOwnership, NodeTableUse, OwnershipSignalInput, SharedTablesSignalInput,
    SignalAvailability, SignalKind, SignalStatus, TableTouchKind,
};

/// One proposed bounded context (structural hypothesis, never ground truth).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClusterProposal {
    /// Stable deterministic id (`bc-1`, `bc-2`, ...).
    pub id: String,
    /// Sorted visible `Cut` node names belonging to this cluster.
    pub members: Vec<String>,
    pub member_count: usize,
}

/// Full bounded-context clustering report (schema v1, ADR 0034).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClusteringReport {
    pub schema_version: u32,
    pub definition: String,
    pub kind: String,
    pub epistemic_note: String,
    pub modularity_q: f64,
    pub resolution: f64,
    pub converged: bool,
    pub levels: usize,
    pub total_sweeps: usize,
    pub diagnostics: Vec<String>,
    pub signals: Vec<SignalStatus>,
    pub clusters: Vec<ClusterProposal>,
    pub unassigned_nodes: Vec<String>,
}

/// Run deterministic multi-signal Leiden-refined Louvain clustering on the
/// visible nodes of `input.view`.
#[tracing::instrument(skip_all)]
pub fn cluster_bounded_contexts(
    input: &ClusteringInput<'_>,
    config: &ClusteringConfig,
) -> Result<ClusteringReport, ArchguardError> {
    let matrix = signals::build_signal_matrix(input, config)?;
    let out = louvain::run_louvain(matrix.node_names.len(), &matrix.combined_adj, config);
    let mut diagnostics = out.diagnostics;
    let unassigned_nodes: Vec<String> = out
        .unassigned
        .iter()
        .map(|&idx| matrix.node_names[idx].clone())
        .collect();
    if !unassigned_nodes.is_empty() && !out.clusters.is_empty() {
        diagnostics.push(format!(
            "{} isolated node(s) had zero coupling across active signals and were placed in unassigned_nodes.",
            unassigned_nodes.len()
        ));
    }
    let clusters: Vec<ClusterProposal> = out
        .clusters
        .iter()
        .enumerate()
        .map(|(i, member_idxs)| {
            let members: Vec<String> = member_idxs
                .iter()
                .map(|&idx| matrix.node_names[idx].clone())
                .collect();
            ClusterProposal {
                id: format!("bc-{}", i + 1),
                member_count: members.len(),
                members,
            }
        })
        .collect();

    Ok(ClusteringReport {
        schema_version: CLUSTERING_SCHEMA_VERSION,
        definition: CLUSTERING_DEFINITION.to_string(),
        kind: CLUSTERING_KIND.to_string(),
        epistemic_note: DEFAULT_EPISTEMIC_NOTE.to_string(),
        modularity_q: out.modularity_q,
        resolution: config.resolution,
        converged: out.converged,
        levels: out.levels,
        total_sweeps: out.total_sweeps,
        diagnostics,
        signals: matrix.signals,
        clusters,
        unassigned_nodes,
    })
}
