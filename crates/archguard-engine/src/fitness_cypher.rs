//! Declarative read-only openCypher constraints (`[[rules.cypher]]`, ADR 0035).
//!
//! With `--features db`, synchronizes an ephemeral in-tempdir `LadybugStore`
//! (never touching `.archguard/graph.db`), runs each sanitized query under the
//! store's timeout and row budget, and emits deterministic
//! `FindingKind::FitnessRule` findings (`fitness:<rule_id>:<sha256>`).
//!
//! Without `--features db` (slim build), honors each rule's `on_unmeasured`
//! policy (`report` default -> non-suppressible `Info`, `fail` -> `Error`)
//! with ID `fitness-unmeasured:<rule_id>`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[cfg(not(feature = "db"))]
use archguard_core::OnUnmeasured;
use archguard_core::{
    AccessMode, ArchguardError, CallAnalysis, CallClass, Config, CypherRule, Finding, FindingKind,
    Graph, NodeKind, Ref, Report, ServiceDependencyKind, ServiceTopology,
};
#[cfg(feature = "db")]
use archguard_core::{Cut, aggregate};
use archguard_semantic::code_metrics::{ClassMetrics, CodeMetricsReport, MethodMetrics};
use archguard_store::{
    QueryResult, RichCallEdge, RichDbTableNode, RichFileNode, RichGraphPayload, RichMethodNode,
    RichServiceCallEdge, RichServiceNode, RichTableAccessEdge, RichTypeNode,
};
use serde_json::{Map as JsonMap, Value as JsonValue};
use sha2::{Digest, Sha256};

/// Maximum rows fetched per openCypher fitness rule (matches store row cap).
pub const CYPHER_RULE_ROW_LIMIT: usize = 1_000;

/// Evaluate all `[[rules.cypher]]` constraints for `check` and fitness gates.
///
/// Returns `Ok(Vec::new())` immediately with zero DB or scanner overhead when
/// `config.rules.cypher` is empty.
#[tracing::instrument(skip_all)]
pub fn evaluate_cypher_rules(
    root: &Path,
    config: &Config,
    file_graph: &Graph,
    report: &Report,
) -> Result<Vec<Finding>, ArchguardError> {
    if config.rules.cypher.is_empty() {
        return Ok(Vec::new());
    }
    #[cfg(feature = "db")]
    {
        evaluate_with_db(root, config, file_graph, report)
    }
    #[cfg(not(feature = "db"))]
    {
        let _ = (root, file_graph, report);
        Ok(evaluate_without_db(&config.rules.cypher))
    }
}

/// Stable length-prefixed SHA-256 fingerprint for one Cypher constraint match:
/// `fitness:<rule_id>:<64-hex-sha256>`.
pub fn cypher_finding_id(rule_id: &str, canonical_row_json: &str) -> String {
    let mut digest = Sha256::new();
    for part in [rule_id, "cypher", canonical_row_json] {
        digest.update((part.len() as u64).to_be_bytes());
        digest.update(part.as_bytes());
    }
    format!("fitness:{rule_id}:{:x}", digest.finalize())
}

/// Convert a [`QueryResult`] for one [`CypherRule`] into deterministically
/// sorted, deduplicated [`Finding`] records.
pub fn findings_from_query_result(rule: &CypherRule, result: &QueryResult) -> Vec<Finding> {
    RowFindingBuilder::build(rule, result)
}

/// Assemble a deterministic [`RichGraphPayload`] from the project's file graph,
/// Git/knowledge evidence, compiler/AST call analysis, and service topology.
#[tracing::instrument(skip_all)]
pub fn build_rich_graph_payload(
    root: &Path,
    config: &Config,
    file_graph: &Graph,
) -> Result<RichGraphPayload, ArchguardError> {
    RichPayloadBuilder::build(root, config, file_graph)
}

fn sort_and_dedup_findings(findings: &mut Vec<Finding>) {
    findings.sort_by(|left, right| {
        left.severity
            .cmp(&right.severity)
            .then_with(|| left.id.cmp(&right.id))
    });
    findings.dedup_by(|a, b| a.id == b.id);
}

#[cfg(feature = "db")]
fn evaluate_with_db(
    root: &Path,
    config: &Config,
    file_graph: &Graph,
    report: &Report,
) -> Result<Vec<Finding>, ArchguardError> {
    let temp_dir = tempfile::tempdir()
        .map_err(|err| ArchguardError::Analysis(format!("cypher rules temp dir: {err}")))?;
    let db_path = temp_dir.path().join("cypher-rules.db");
    let mut store = archguard_store::LadybugStore::open(&db_path)?;
    let view_graph = aggregate(
        file_graph,
        &Cut::at_depth(file_graph, config.modules.depth as usize),
    );
    let needs_rich = config.rules.cypher.iter().any(|rule| rule.rich_graph);
    if needs_rich {
        let payload = build_rich_graph_payload(root, config, file_graph)?;
        store.sync_rich(&view_graph, report, &payload)?;
    } else {
        store.sync(&view_graph, report)?;
    }

    let mut findings = Vec::new();
    for rule in &config.rules.cypher {
        let result = store
            .query(&rule.query, CYPHER_RULE_ROW_LIMIT)
            .map_err(|err| ArchguardError::Analysis(format!("cypher rule '{}': {err}", rule.id)))?;
        findings.extend(findings_from_query_result(rule, &result));
    }
    sort_and_dedup_findings(&mut findings);
    Ok(findings)
}

#[cfg(not(feature = "db"))]
fn evaluate_without_db(rules: &[CypherRule]) -> Vec<Finding> {
    let mut findings: Vec<Finding> = rules
        .iter()
        .map(|rule| {
            let severity = rule.on_unmeasured.unwrap_or(OnUnmeasured::Report).severity();
            Finding {
                kind: FindingKind::FitnessRule,
                id: format!("fitness-unmeasured:{}", rule.id),
                severity,
                nodes: Vec::new(),
                edge_count: 0,
                cycles_sampled: 0,
                sampling: None,
                suggested_cuts: Vec::new(),
                evidence: Vec::new(),
                message: Some(format!(
                    "Cypher rule {:?} could not be evaluated: this build lacks '--features db' (LadybugDB store unavailable).",
                    rule.id
                )),
            }
        })
        .collect();
    sort_and_dedup_findings(&mut findings);
    findings
}

struct RowFindingBuilder;

impl RowFindingBuilder {
    fn build(rule: &CypherRule, result: &QueryResult) -> Vec<Finding> {
        if result.rows.is_empty() {
            return Vec::new();
        }
        let mut keyed: Vec<(String, &[JsonValue])> = result
            .rows
            .iter()
            .map(|row| {
                (
                    Self::canonical_row_json(&result.columns, row),
                    row.as_slice(),
                )
            })
            .collect();
        keyed.sort_by(|a, b| a.0.cmp(&b.0));
        keyed.dedup_by(|a, b| a.0 == b.0);

        keyed
            .into_iter()
            .map(|(canonical, row)| Self::row_to_finding(rule, result, &canonical, row))
            .collect()
    }

    fn row_to_finding(
        rule: &CypherRule,
        result: &QueryResult,
        canonical_json: &str,
        row: &[JsonValue],
    ) -> Finding {
        let summary = Self::format_row_summary(&result.columns, row);
        let nodes = Self::extract_nodes(row);
        let evidence = Self::extract_evidence(&result.columns, row, &summary);
        let message = Self::format_message(rule, &summary, result.truncated);
        Finding {
            kind: FindingKind::FitnessRule,
            id: cypher_finding_id(&rule.id, canonical_json),
            severity: rule.severity.into(),
            nodes,
            edge_count: 0,
            cycles_sampled: 0,
            sampling: None,
            suggested_cuts: Vec::new(),
            evidence,
            message: Some(message),
        }
    }

    fn canonical_row_json(columns: &[String], row: &[JsonValue]) -> String {
        let mut map = BTreeMap::new();
        for (idx, val) in row.iter().enumerate() {
            let key = columns
                .get(idx)
                .cloned()
                .unwrap_or_else(|| format!("col_{idx}"));
            map.insert(key, Self::canonicalize_json(val));
        }
        serde_json::to_string(&map).unwrap_or_else(|_| "{}".into())
    }

    fn canonicalize_json(value: &JsonValue) -> JsonValue {
        match value {
            JsonValue::Array(items) => {
                JsonValue::Array(items.iter().map(Self::canonicalize_json).collect())
            }
            JsonValue::Object(entries) => {
                let mut sorted: Vec<(&String, &JsonValue)> = entries.iter().collect();
                sorted.sort_by(|a, b| a.0.cmp(b.0));
                let mut out = JsonMap::with_capacity(sorted.len());
                for (k, v) in sorted {
                    out.insert(k.clone(), Self::canonicalize_json(v));
                }
                JsonValue::Object(out)
            }
            other => other.clone(),
        }
    }

    fn format_row_summary(columns: &[String], row: &[JsonValue]) -> String {
        row.iter()
            .enumerate()
            .map(|(idx, val)| {
                let col = columns.get(idx).map(String::as_str).unwrap_or("value");
                format!("{col}={}", Self::render_cell(val))
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn render_cell(val: &JsonValue) -> String {
        match val {
            JsonValue::String(s) => s.clone(),
            JsonValue::Null => "null".into(),
            other => other.to_string(),
        }
    }

    fn format_message(rule: &CypherRule, summary: &str, truncated: bool) -> String {
        let mut msg = if rule.message.trim().is_empty() {
            format!("Cypher rule {:?} matched violation", rule.id)
        } else {
            rule.message.trim().to_string()
        };
        if !summary.is_empty() {
            msg.push_str(&format!(" ({summary})"));
        }
        if truncated {
            msg.push_str(&format!(" [truncated at {CYPHER_RULE_ROW_LIMIT} rows]"));
        }
        msg
    }

    fn extract_nodes(row: &[JsonValue]) -> Vec<String> {
        let mut nodes = BTreeSet::new();
        for cell in row {
            match cell {
                JsonValue::String(text) if !text.trim().is_empty() => {
                    nodes.insert(text.clone());
                }
                JsonValue::Object(map) => {
                    for key in ["name", "path", "id"] {
                        if let Some(JsonValue::String(text)) = map.get(key)
                            && !text.trim().is_empty()
                        {
                            nodes.insert(text.clone());
                            break;
                        }
                    }
                }
                _ => {}
            }
        }
        nodes.into_iter().collect()
    }

    fn extract_evidence(columns: &[String], row: &[JsonValue], summary: &str) -> Vec<Ref> {
        let mut file: Option<String> = None;
        let mut line: Option<u32> = None;
        for (idx, cell) in row.iter().enumerate() {
            let col = columns
                .get(idx)
                .map(|c| c.to_ascii_lowercase())
                .unwrap_or_default();
            Self::inspect_evidence_cell(&col, cell, &mut file, &mut line);
        }
        file.map(|path| {
            vec![Ref {
                file: path,
                line: line.unwrap_or(1).max(1),
                raw: summary.to_string(),
            }]
        })
        .unwrap_or_default()
    }

    fn inspect_evidence_cell(
        col: &str,
        cell: &JsonValue,
        file: &mut Option<String>,
        line: &mut Option<u32>,
    ) {
        if file.is_none()
            && Self::is_file_column(col)
            && let JsonValue::String(path) = cell
            && !path.trim().is_empty()
        {
            *file = Some(path.clone());
        } else if line.is_none()
            && Self::is_line_column(col)
            && let Some(n) = cell.as_u64().and_then(|v| u32::try_from(v).ok())
        {
            *line = Some(n);
        } else if let JsonValue::Object(map) = cell {
            Self::inspect_evidence_object(map, file, line);
        }
    }

    fn inspect_evidence_object(
        map: &JsonMap<String, JsonValue>,
        file: &mut Option<String>,
        line: &mut Option<u32>,
    ) {
        if file.is_none() {
            for key in ["file", "path"] {
                if let Some(JsonValue::String(path)) = map.get(key)
                    && !path.trim().is_empty()
                {
                    *file = Some(path.clone());
                    break;
                }
            }
        }
        if line.is_none()
            && let Some(n) = map
                .get("line")
                .and_then(JsonValue::as_u64)
                .and_then(|v| u32::try_from(v).ok())
        {
            *line = Some(n);
        }
    }

    fn is_file_column(col: &str) -> bool {
        matches!(col, "file" | "path") || col.ends_with(".file") || col.ends_with(".path")
    }

    fn is_line_column(col: &str) -> bool {
        col == "line" || col.ends_with(".line")
    }
}

struct RichPayloadBuilder;

impl RichPayloadBuilder {
    fn build(
        root: &Path,
        config: &Config,
        file_graph: &Graph,
    ) -> Result<RichGraphPayload, ArchguardError> {
        let mut payload = RichGraphPayload::default();
        let mut files = Self::collect_files(root, config, file_graph)?;
        let calls = archguard_semantic::analyze_calls(root, config);
        let metrics = archguard_semantic::code_metrics::code_metrics(&calls);
        Self::populate_types(&calls, &metrics, &mut files, &mut payload);
        Self::populate_methods_and_calls(&calls, &metrics, &mut payload);
        let topology = archguard_services::analyze_services_with_config(
            root,
            &config.services,
            Some(file_graph),
        )?;
        Self::populate_services_and_tables(&topology, &mut payload);
        payload.files = files.into_values().collect();
        Ok(payload)
    }

    fn collect_files(
        root: &Path,
        config: &Config,
        file_graph: &Graph,
    ) -> Result<BTreeMap<String, RichFileNode>, ArchguardError> {
        let sources = crate::review_sources::collect_review_sources(
            root,
            config,
            file_graph,
            &config.review.git_since,
        )?;
        let knowledge = crate::knowledge_metrics::knowledge_metrics(root, config, file_graph)?;
        let source_by_id: BTreeMap<_, _> = sources.files.iter().map(|s| (s.node_id, s)).collect();
        let km_by_node: BTreeMap<_, _> = knowledge
            .files
            .iter()
            .map(|k| (k.node.as_str(), k))
            .collect();
        let git_ok = knowledge.status != "unavailable";
        let mut files = BTreeMap::new();
        for node in &file_graph.nodes {
            if node.kind != NodeKind::File {
                continue;
            }
            let src = source_by_id.get(&node.id).copied();
            let km = km_by_node.get(node.name.as_str()).copied();
            let path = src
                .and_then(|s| s.path.clone())
                .unwrap_or_else(|| node.name.clone());
            files.insert(
                path.clone(),
                RichFileNode {
                    path,
                    lang: node.lang.clone().unwrap_or_default(),
                    loc: src.and_then(|s| s.lines).map(|v| v as i64),
                    churn: src.and_then(|s| s.changes).map(i64::from),
                    contributors: km
                        .filter(|k| git_ok && k.touches > 0)
                        .map(|k| k.contributors as i64),
                    bus_factor_50: km.and_then(|k| k.bus_factor_50).map(|v| v as i64),
                    active_days: src.and_then(|s| s.active_days).map(i64::from),
                },
            );
        }
        Ok(files)
    }

    fn populate_types(
        calls: &CallAnalysis,
        metrics: &CodeMetricsReport,
        files: &mut BTreeMap<String, RichFileNode>,
        payload: &mut RichGraphPayload,
    ) {
        let metrics_by_id: BTreeMap<&str, &ClassMetrics> = metrics
            .classes
            .iter()
            .map(|c| (c.class_id.as_str(), c))
            .collect();
        for class in &calls.classes {
            Self::ensure_file_node(files, &class.file, class.language.as_deref());
            payload.types.push(Self::build_type_node(
                class,
                metrics_by_id.get(class.id.as_str()).copied(),
            ));
            if !class.file.is_empty() {
                payload
                    .declares_type
                    .push((class.file.clone(), class.id.clone()));
            }
        }
        Self::populate_inheritance(calls, payload);
    }

    fn ensure_file_node(
        files: &mut BTreeMap<String, RichFileNode>,
        path: &str,
        lang: Option<&str>,
    ) {
        if path.is_empty() || files.contains_key(path) {
            return;
        }
        files.insert(
            path.to_string(),
            RichFileNode {
                path: path.to_string(),
                lang: lang.unwrap_or_default().to_string(),
                ..RichFileNode::default()
            },
        );
    }

    fn build_type_node(class: &CallClass, cm: Option<&ClassMetrics>) -> RichTypeNode {
        RichTypeNode {
            id: class.id.clone(),
            name: class.name.clone(),
            kind: class.kind.clone(),
            package: class.package.clone(),
            file: class.file.clone(),
            is_abstract: class.is_abstract,
            visibility: class.visibility.clone(),
            cbo: cm.and_then(|m| m.cbo.value).map(|v| v as i64),
            rfc: cm.and_then(|m| m.rfc.value).map(|v| v as i64),
            dit: cm.and_then(|m| m.dit.value).map(|v| v as i64),
            noc: cm.and_then(|m| m.noc.value).map(|v| v as i64),
            wmc: cm.and_then(|m| m.wmc.value).map(|v| v as i64),
            lcom4: cm.and_then(|m| m.lcom4).map(|v| v as i64),
        }
    }

    fn populate_inheritance(calls: &CallAnalysis, payload: &mut RichGraphPayload) {
        let by_id: BTreeMap<&str, &CallClass> =
            calls.classes.iter().map(|c| (c.id.as_str(), c)).collect();
        let by_short = Self::index_classes_by_short(&calls.classes);
        let mut extends = Self::collect_declared_extends(calls, &by_id, &by_short);
        let mut implements = BTreeSet::new();
        for class in &calls.classes {
            Self::record_class_supertypes(class, &by_id, &by_short, &mut extends, &mut implements);
        }
        payload.extends.extend(extends);
        payload.implements.extend(implements);
    }

    fn index_classes_by_short(classes: &[CallClass]) -> BTreeMap<(&str, &str), Vec<&CallClass>> {
        let mut by_short: BTreeMap<(&str, &str), Vec<&CallClass>> = BTreeMap::new();
        for class in classes {
            let lang = class.language.as_deref().unwrap_or("");
            by_short
                .entry((lang, class.name.as_str()))
                .or_default()
                .push(class);
        }
        by_short
    }

    fn collect_declared_extends(
        calls: &CallAnalysis,
        by_id: &BTreeMap<&str, &CallClass>,
        by_short: &BTreeMap<(&str, &str), Vec<&CallClass>>,
    ) -> BTreeSet<(String, String)> {
        let mut extends = BTreeSet::new();
        for inh in calls.details.iter().flat_map(|d| &d.inheritance) {
            if let Some(base) = inh.base_class.as_deref()
                && let Some(cls) = by_id.get(inh.class_id.as_str())
                && let Some(target) = Self::resolve_supertype(base, cls, by_id, by_short)
                && target.id != cls.id
            {
                extends.insert((cls.id.clone(), target.id.clone()));
            }
        }
        extends
    }

    fn record_class_supertypes(
        class: &CallClass,
        by_id: &BTreeMap<&str, &CallClass>,
        by_short: &BTreeMap<(&str, &str), Vec<&CallClass>>,
        extends: &mut BTreeSet<(String, String)>,
        implements: &mut BTreeSet<(String, String)>,
    ) {
        for sup in &class.supertypes {
            let Some(target) = Self::resolve_supertype(sup, class, by_id, by_short) else {
                continue;
            };
            if target.id == class.id {
                continue;
            }
            let pair = (class.id.clone(), target.id.clone());
            if extends.contains(&pair) {
                continue;
            }
            if Self::is_interface_kind(&target.kind) && !Self::is_interface_kind(&class.kind) {
                implements.insert(pair);
            } else {
                extends.insert(pair);
            }
        }
    }

    fn resolve_supertype<'a>(
        sup: &str,
        owner: &CallClass,
        by_id: &BTreeMap<&'a str, &'a CallClass>,
        by_short: &BTreeMap<(&'a str, &'a str), Vec<&'a CallClass>>,
    ) -> Option<&'a CallClass> {
        if let Some(&cls) = by_id.get(sup) {
            return Some(cls);
        }
        let stripped = sup
            .split_once(':')
            .filter(|(p, r)| !r.starts_with(':') && p.bytes().all(|b| b.is_ascii_alphanumeric()))
            .map_or(sup, |(_, r)| r);
        if let Some(&cls) = by_id.get(stripped) {
            return Some(cls);
        }
        let short = stripped.rsplit(['.', '/', ':']).next().unwrap_or(stripped);
        let lang = owner.language.as_deref().unwrap_or("");
        let candidates = by_short.get(&(lang, short))?;
        (candidates.len() == 1).then(|| candidates[0])
    }

    fn is_interface_kind(kind: &str) -> bool {
        matches!(
            kind.to_ascii_lowercase().as_str(),
            "interface" | "trait" | "protocol"
        )
    }

    fn populate_methods_and_calls(
        calls: &CallAnalysis,
        metrics: &CodeMetricsReport,
        payload: &mut RichGraphPayload,
    ) {
        let method_metrics: BTreeMap<&str, &MethodMetrics> = metrics
            .methods
            .iter()
            .map(|m| (m.method_id.as_str(), m))
            .collect();
        let method_loops: BTreeMap<&str, i64> = calls
            .details
            .iter()
            .flat_map(|d| &d.method_loops)
            .map(|l| (l.method_id.as_str(), i64::from(l.max_loop_depth)))
            .collect();
        let mut call_loops: BTreeMap<(&str, Option<&str>, &str, u32), i64> = BTreeMap::new();
        for site in calls.details.iter().flat_map(|d| &d.call_loops) {
            let key = (
                site.from_method.as_str(),
                site.to_method.as_deref(),
                site.file.as_str(),
                site.line,
            );
            call_loops
                .entry(key)
                .and_modify(|depth| *depth = (*depth).max(i64::from(site.loop_depth)))
                .or_insert(i64::from(site.loop_depth));
        }

        for method in &calls.methods {
            let mm = method_metrics.get(method.id.as_str()).copied();
            payload.methods.push(RichMethodNode {
                id: method.id.clone(),
                class_id: method.class_id.clone(),
                name: method.name.clone(),
                signature: method.signature.clone(),
                file: method.file.clone(),
                line: i64::from(method.line),
                cyclomatic: method.complexity.as_ref().map(|c| i64::from(c.cyclomatic)),
                cognitive: mm.and_then(|m| m.cognitive).map(i64::from),
                loop_depth: method_loops.get(method.id.as_str()).copied(),
                transitive_loop_depth: None,
            });
            payload
                .declares_method
                .push((method.class_id.clone(), method.id.clone()));
        }

        for call in &calls.calls {
            if call.resolution != "project" {
                continue;
            }
            let (Some(from_method), Some(to_method)) = (&call.from_method, &call.to_method) else {
                continue;
            };
            let key = (
                from_method.as_str(),
                Some(to_method.as_str()),
                call.file.as_str(),
                call.line,
            );
            let depth = call_loops.get(&key).copied().unwrap_or(0);
            payload.calls.push(RichCallEdge {
                from_method: from_method.clone(),
                to_method: to_method.clone(),
                dispatch: call.dispatch.clone(),
                file: call.file.clone(),
                line: i64::from(call.line),
                in_loop_depth: depth,
            });
        }
    }

    fn populate_services_and_tables(topology: &ServiceTopology, payload: &mut RichGraphPayload) {
        let mut services = Self::collect_service_nodes(topology);
        for dep in &topology.dependencies {
            if dep.from.starts_with("shared-lib:") {
                continue;
            }
            Self::ensure_service_node(&mut services, &dep.from);
            Self::ensure_service_node(&mut services, &dep.to);
            payload.calls_service.push(RichServiceCallEdge {
                from_service: dep.from.clone(),
                to_service: dep.to.clone(),
                kind: Self::dep_kind_label(dep.kind).to_string(),
                self_call: dep.from == dep.to,
            });
        }
        for sc in &topology.self_calls {
            Self::ensure_service_node(&mut services, &sc.service);
            payload.calls_service.push(RichServiceCallEdge {
                from_service: sc.service.clone(),
                to_service: sc.service.clone(),
                kind: Self::dep_kind_label(sc.kind).to_string(),
                self_call: true,
            });
        }
        Self::populate_db_tables(topology, &mut services, payload);
        payload.services = services.into_values().collect();
    }

    fn collect_service_nodes(topology: &ServiceTopology) -> BTreeMap<String, RichServiceNode> {
        let project_runtime: BTreeMap<&str, Option<&str>> = topology
            .projects
            .iter()
            .map(|p| (p.id.as_str(), p.runtime.as_deref()))
            .collect();
        let mut services = BTreeMap::new();
        for svc in &topology.services {
            let runtime = svc
                .project
                .as_deref()
                .and_then(|pid| project_runtime.get(pid).copied().flatten())
                .map(str::to_string);
            services.insert(
                svc.id.clone(),
                RichServiceNode {
                    name: svc.id.clone(),
                    kind: "service".into(),
                    runtime,
                },
            );
        }
        for proj in &topology.projects {
            if proj.kind == "application" {
                services
                    .entry(proj.id.clone())
                    .or_insert_with(|| RichServiceNode {
                        name: proj.id.clone(),
                        kind: proj.kind.clone(),
                        runtime: proj.runtime.clone(),
                    });
            }
        }
        services
    }

    fn ensure_service_node(services: &mut BTreeMap<String, RichServiceNode>, name: &str) {
        if name.is_empty() || services.contains_key(name) {
            return;
        }
        services.insert(
            name.to_string(),
            RichServiceNode {
                name: name.to_string(),
                kind: "service".into(),
                runtime: None,
            },
        );
    }

    fn populate_db_tables(
        topology: &ServiceTopology,
        services: &mut BTreeMap<String, RichServiceNode>,
        payload: &mut RichGraphPayload,
    ) {
        let mut tables: BTreeMap<String, RichDbTableNode> = BTreeMap::new();
        let mut modes: BTreeMap<(String, String), (bool, bool)> = BTreeMap::new();
        for tbl in &topology.datastores.tables {
            Self::ensure_service_node(services, &tbl.service);
            let id = Self::canonical_table_id(tbl.schema.as_deref(), &tbl.name);
            tables.entry(id.clone()).or_insert_with(|| RichDbTableNode {
                id,
                service: tbl.service.clone(),
                schema: tbl.schema.clone(),
                name: tbl.name.clone(),
            });
        }
        for access in &topology.datastores.accesses {
            Self::ensure_service_node(services, &access.service);
            let id = Self::canonical_table_id(access.schema.as_deref(), &access.table);
            tables.entry(id.clone()).or_insert_with(|| RichDbTableNode {
                id: id.clone(),
                service: access.service.clone(),
                schema: access.schema.clone(),
                name: access.table.clone(),
            });
            let flags = modes.entry((access.service.clone(), id)).or_default();
            match access.mode {
                AccessMode::Read => flags.0 = true,
                AccessMode::Write => flags.1 = true,
            }
        }
        payload.db_tables = tables.into_values().collect();
        payload.accesses_table = modes
            .into_iter()
            .map(|((service, table_id), (read, write))| RichTableAccessEdge {
                service,
                table_id,
                mode: match (read, write) {
                    (true, true) => "read_write",
                    (false, true) => "write",
                    _ => "read",
                }
                .into(),
            })
            .collect();
    }

    fn canonical_table_id(schema: Option<&str>, name: &str) -> String {
        match schema.filter(|s| !s.is_empty()) {
            Some(s) => format!("{s}.{name}"),
            None => name.to_string(),
        }
    }

    fn dep_kind_label(kind: ServiceDependencyKind) -> &'static str {
        match kind {
            ServiceDependencyKind::Startup => "startup",
            ServiceDependencyKind::ConfiguredHttp => "configured_http",
            ServiceDependencyKind::HttpCall => "http",
            ServiceDependencyKind::GrpcCall => "grpc",
            ServiceDependencyKind::Event => "event",
            ServiceDependencyKind::ConfiguredReference => "configured_reference",
        }
    }
}
