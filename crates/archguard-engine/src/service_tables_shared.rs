//! Which tables a service's datastore usage owns, and which of a shared database's
//! tables two services share (ADR 0012).
use super::sql_ddl::{self, NO_TABLES};
use archguard_core::{ServiceDatastores, ServiceTopology, SharedDatastoreScope};
use archguard_flow_common::support::diagnostic;
use std::collections::{BTreeMap, BTreeSet};

const SEVERAL: &str =
    "Service uses several relational datastores; its tables are not attributed to one of them.";

/// Gives each service's tables to its datastore usage when that is the service's only
/// datastore with tables; with several, which table lives where stays unknown.
pub(super) fn attribute(report: &mut ServiceTopology) {
    let d = &report.datastores;
    let mut by_service: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for t in &d.tables {
        by_service
            .entry(&t.service)
            .or_default()
            .push(t.name.clone());
    }
    let relational: Vec<bool> = d
        .usages
        .iter()
        .map(|u| has_tables(d, &u.datastore))
        .collect();
    let mut assigned = Vec::new();
    let mut several = BTreeSet::new();
    for (i, usage) in d.usages.iter().enumerate() {
        let Some(names) = by_service.get(usage.service.as_str()) else {
            continue;
        };
        let count = (0..d.usages.len())
            .filter(|&j| relational[j] && d.usages[j].service == usage.service)
            .count();
        match count {
            1 if relational[i] => assigned.push((i, names.clone())),
            1 | 0 => {}
            _ => {
                several.insert(usage.service.clone());
            }
        }
    }
    for (i, names) in assigned {
        report.datastores.usages[i].tables = names;
    }
    for service in several {
        let short = service.rsplit(':').next().unwrap_or(&service).to_owned();
        diagnostic(report, ".", Some(&short), SEVERAL);
    }
}

/// Shared databases become shared tables when two services name the same table, or
/// are marked disjoint when every service's tables are known and none repeats.
pub(super) fn refine(report: &mut ServiceTopology, gaps: &BTreeSet<String>) {
    let usages = &report.datastores.usages;
    let schemas: BTreeMap<(&str, &str), Option<&str>> = report
        .datastores
        .tables
        .iter()
        .map(|t| ((t.service.as_str(), t.name.as_str()), t.schema.as_deref()))
        .collect();
    for shared in &mut report.datastores.shared {
        if shared.scope != SharedDatastoreScope::Database {
            continue;
        }
        let mut named: BTreeMap<&str, Vec<Option<&str>>> = BTreeMap::new();
        let mut all_known = true;
        for service in &shared.services {
            let tables = usages
                .iter()
                .find(|u| {
                    &u.service == service
                        && u.datastore == shared.datastore
                        && u.database == shared.database
                })
                .map_or(&[][..], |u| &u.tables[..]);
            all_known &= !tables.is_empty() && !gaps.contains(service);
            for name in tables {
                let schema = schemas.get(&(service.as_str(), name.as_str())).copied();
                named.entry(name).or_default().push(schema.flatten());
            }
        }
        let common: Vec<String> = named
            .into_iter()
            .filter(|(_, s)| sql_ddl::share_schema(s))
            .map(|(t, _)| t.to_owned())
            .collect();
        shared.disjoint_tables = all_known && common.is_empty();
        if !common.is_empty() {
            shared.scope = SharedDatastoreScope::Table;
            shared.tables = common;
        }
    }
}

pub(super) fn has_tables(d: &ServiceDatastores, id: &str) -> bool {
    d.nodes
        .iter()
        .find(|n| n.id == id)
        .and_then(|n| n.engine.as_deref())
        .is_none_or(|e| !NO_TABLES.contains(&e))
}
