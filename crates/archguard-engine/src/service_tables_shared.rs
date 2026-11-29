//! Which tables a service's datastore usage owns, and which of a shared database's
//! tables two services share (ADR 0012).
use super::sql_ddl::NO_TABLES;
use archguard_core::{
    AccessMode, ServiceDatastores, ServiceTopology, SharedDatastoreScope, SharedTableWriters,
    TableAccess,
};
use archguard_flow_common::support::diagnostic;
use std::collections::{BTreeMap, BTreeSet};

const SEVERAL: &str =
    "Service uses several relational datastores; its tables are not attributed to one of them.";

/// Indices of each service's relational usages: the one rule that decides whose tables
/// and accesses belong to a datastore (exactly one usage).
fn relational_usages(d: &ServiceDatastores) -> BTreeMap<&str, Vec<usize>> {
    let mut out: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, usage) in d.usages.iter().enumerate() {
        if has_tables(d, &usage.datastore) {
            out.entry(&usage.service).or_default().push(i);
        }
    }
    out
}

/// Gives each service's tables to its datastore usage when that is the service's only
/// datastore with tables; with several, which table lives where stays unknown (also
/// reported for a service that only has accesses).
pub(super) fn attribute(report: &mut ServiceTopology) {
    let d = &report.datastores;
    let mut by_service: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for t in &d.tables {
        by_service
            .entry(&t.service)
            .or_default()
            .push(t.name.clone());
    }
    let accessed: BTreeSet<&str> = d.accesses.iter().map(|a| a.service.as_str()).collect();
    let mut assigned = Vec::new();
    let mut several = BTreeSet::new();
    for (service, usages) in relational_usages(d) {
        let names = by_service.get(service);
        match usages.as_slice() {
            [i] => assigned.extend(names.map(|n| (*i, n.clone()))),
            [_, _, ..] if names.is_some() || accessed.contains(service) => {
                several.insert(service.to_owned());
            }
            _ => {}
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

/// Per table, the schemas (`None`: unnamed) each service names it with.
type Names<'a> = BTreeMap<&'a str, BTreeMap<&'a str, BTreeSet<Option<&'a str>>>>;

/// Which services of one table can be the same table as another service's: a schema
/// counts only when both sides name one (spec E11). Counted once, answered in O(1).
struct Sharing<'a> {
    services: usize,
    unnamed: usize,
    by_schema: BTreeMap<&'a str, usize>,
}

impl<'a> Sharing<'a> {
    fn new(table: &BTreeMap<&'a str, BTreeSet<Option<&'a str>>>) -> Self {
        let mut by_schema = BTreeMap::new();
        let mut unnamed = 0;
        for set in table.values() {
            unnamed += usize::from(set.contains(&None));
            for schema in set.iter().flatten() {
                *by_schema.entry(*schema).or_default() += 1;
            }
        }
        Sharing {
            services: table.len(),
            unnamed,
            by_schema,
        }
    }

    /// Whether another service names the table with a compatible schema.
    fn has_partner(&self, schemas: &BTreeSet<Option<&str>>) -> bool {
        let own_unnamed = usize::from(schemas.contains(&None));
        schemas.iter().any(|s| match s {
            None => self.services >= 2,
            Some(x) => self.unnamed > own_unnamed || self.by_schema[x] > 1,
        })
    }
}

/// What one shared database turns into.
struct Refined {
    disjoint: bool,
    tables: Vec<String>,
    writers: Vec<SharedTableWriters>,
}

/// The tables each sharing service names (attributed tables, and accesses when the
/// database is the service's only relational one) and those it writes.
fn names_of<'a>(
    report: &'a ServiceTopology,
    shared: &'a archguard_core::SharedDatastore,
    gaps: &BTreeSet<String>,
    accesses: &BTreeMap<&'a str, Vec<&'a TableAccess>>,
    relational: &BTreeMap<&str, Vec<usize>>,
) -> (bool, Names<'a>, Names<'a>) {
    let d = &report.datastores;
    let schemas: BTreeMap<(&str, &str), Option<&str>> = d
        .tables
        .iter()
        .map(|t| ((t.service.as_str(), t.name.as_str()), t.schema.as_deref()))
        .collect();
    let (mut named, mut written): (Names, Names) = (BTreeMap::new(), BTreeMap::new());
    let mut all_known = true;
    for service in &shared.services {
        let found = d.usages.iter().position(|u| {
            &u.service == service
                && u.datastore == shared.datastore
                && u.database == shared.database
        });
        let tables = found.map_or(&[][..], |i| &d.usages[i].tables[..]);
        all_known &= !tables.is_empty() && !gaps.contains(service);
        for name in tables {
            let schema = schemas.get(&(service.as_str(), name.as_str())).copied();
            named
                .entry(name)
                .or_default()
                .entry(service)
                .or_default()
                .insert(schema.flatten());
        }
        let only = found.is_some_and(|i| relational.get(service.as_str()) == Some(&vec![i]));
        for a in accesses
            .get(service.as_str())
            .filter(|_| only)
            .into_iter()
            .flatten()
        {
            let schema = a.schema.as_deref();
            let add = |m: &mut Names<'a>| {
                m.entry(&a.table)
                    .or_default()
                    .entry(service)
                    .or_default()
                    .insert(schema);
            };
            add(&mut named);
            if a.mode == AccessMode::Write {
                add(&mut written);
            }
        }
    }
    (all_known, named, written)
}

fn evaluate(
    report: &ServiceTopology,
    shared: &archguard_core::SharedDatastore,
    gaps: &BTreeSet<String>,
    accesses: &BTreeMap<&str, Vec<&TableAccess>>,
    relational: &BTreeMap<&str, Vec<usize>>,
) -> Refined {
    let (all_known, named, written) = names_of(report, shared, gaps, accesses, relational);
    let mut tables = Vec::new();
    let mut writers = Vec::new();
    for (table, services) in &named {
        let sharing = Sharing::new(services);
        if !services.values().any(|s| sharing.has_partner(s)) {
            continue;
        }
        tables.push((*table).to_owned());
        let who: Vec<String> = written
            .get(table)
            .into_iter()
            .flatten()
            .filter(|(_, s)| sharing.has_partner(s))
            .map(|(service, _)| (*service).to_owned())
            .collect();
        if !who.is_empty() {
            writers.push(SharedTableWriters {
                table: (*table).to_owned(),
                services: who,
            });
        }
    }
    Refined {
        disjoint: all_known && tables.is_empty(),
        tables,
        writers,
    }
}

/// Shared databases become shared tables when two services name the same table (in
/// their source or in a SQL access), with the writers of each; or are marked disjoint
/// when every service's tables are known, no SQL stays unread and none repeats.
pub(super) fn refine(report: &mut ServiceTopology, gaps: &BTreeSet<String>) {
    let relational = relational_usages(&report.datastores);
    let mut accesses: BTreeMap<&str, Vec<&TableAccess>> = BTreeMap::new();
    for a in &report.datastores.accesses {
        accesses.entry(&a.service).or_default().push(a);
    }
    let refined: Vec<(usize, Refined)> = report
        .datastores
        .shared
        .iter()
        .enumerate()
        .filter(|(_, s)| s.scope == SharedDatastoreScope::Database)
        .map(|(k, s)| (k, evaluate(report, s, gaps, &accesses, &relational)))
        .collect();
    for (k, r) in refined {
        let shared = &mut report.datastores.shared[k];
        shared.disjoint_tables = r.disjoint;
        if !r.tables.is_empty() {
            shared.scope = SharedDatastoreScope::Table;
            shared.tables = r.tables;
            shared.writers = r.writers;
        }
    }
}

fn has_tables(d: &ServiceDatastores, id: &str) -> bool {
    d.nodes
        .iter()
        .find(|n| n.id == id)
        .and_then(|n| n.engine.as_deref())
        .is_none_or(|e| !NO_TABLES.contains(&e))
}
