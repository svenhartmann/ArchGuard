//! Per table of a datastore: the services that read it and the services that write it (ADR 0012).
//! Read from `ServiceDatastores.accesses`; nothing is recomputed.

use std::collections::{BTreeMap, BTreeSet};

use archguard_engine::core::{AccessMode, ServiceTopology, schemas_match};

use super::model::name;
use super::objects::{Line, line};

/// One line (kind 11) per accessed table of `services` (those with a single relational
/// datastore, the rule of the tables): text the table (`schema.table`), detail the readers,
/// file the writers (both sorted, comma-joined), flags the writer count; two or more warn.
/// A table is one line per schema it is named with; an unnamed access belongs to every one
/// of them (`schemas_match`, the rule of `archguard services`).
pub fn rows(t: &ServiceTopology, services: &[&str], out: &mut Vec<Line>) {
    type Who<'a> = (BTreeSet<&'a str>, BTreeSet<&'a str>);
    let mine: Vec<_> = (t.datastores.accesses.iter())
        .filter(|a| services.contains(&a.service.as_str()))
        .collect();
    let mut schemas: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for a in &mine {
        let named = schemas.entry(&a.table).or_default();
        named.extend(a.schema.as_deref());
    }
    let mut tables: BTreeMap<(Option<&str>, &str), Who> = BTreeMap::new();
    for a in mine {
        let named = &schemas[a.table.as_str()];
        let keys: Vec<Option<&str>> = match named.is_empty() {
            true => vec![None],
            false => (named.iter().copied())
                .filter(|s| schemas_match(a.schema.as_deref(), Some(s)))
                .map(Some)
                .collect(),
        };
        for schema in keys {
            let who = tables.entry((schema, &a.table)).or_default();
            let side = if a.mode == AccessMode::Write {
                &mut who.1
            } else {
                &mut who.0
            };
            side.insert(&a.service);
        }
    }
    let names = |ids: &BTreeSet<&str>| {
        let mut n: Vec<&str> = ids.iter().map(|id| name(t, id)).collect();
        n.sort();
        n.join(", ")
    };
    for ((schema, table), (readers, writers)) in &tables {
        let text = schema.map_or(table.to_string(), |s| format!("{s}.{table}"));
        out.push(Line {
            file: names(writers),
            flags: writers.len() as i32,
            ..line(11, &text, &names(readers))
        });
    }
}

#[cfg(test)]
mod tests {
    use archguard_engine::core::{
        AccessMode, Datastore, DatastoreUsage, Service, ServiceTopology, TableAccess,
    };

    use crate::db_ui::objects::single_store;

    fn service(id: &str) -> Service {
        Service {
            id: id.into(),
            name: id.into(),
            compose_file: "compose.yaml".into(),
            build_context: None,
            networks: vec![],
            profiles: vec![],
            project: None,
        }
    }

    fn store(id: &str, engine: &str) -> Datastore {
        Datastore {
            id: id.into(),
            engine: Some(engine.into()),
            service: None,
            host: None,
            port: None,
            evidence: vec![],
        }
    }

    fn usage(service: &str, ds: &str) -> DatastoreUsage {
        DatastoreUsage {
            service: service.into(),
            datastore: ds.into(),
            database: None,
            evidence: vec![],
            tables: vec![],
        }
    }

    fn access(service: &str, table: &str, schema: Option<&str>, mode: AccessMode) -> TableAccess {
        TableAccess {
            service: service.into(),
            table: table.into(),
            schema: schema.map(Into::into),
            mode,
            evidence: vec![],
        }
    }

    /// a, b, c use one relational store; d uses two, so its accesses belong to none.
    fn topology(mut accesses: Vec<TableAccess>) -> ServiceTopology {
        use AccessMode::{Read, Write};
        let mut t = ServiceTopology {
            services: ["a", "b", "c", "d"].map(service).to_vec(),
            ..Default::default()
        };
        t.datastores.nodes = vec![store("pg", "postgresql"), store("my", "mysql")];
        t.datastores.usages = vec![
            usage("a", "pg"),
            usage("b", "pg"),
            usage("c", "pg"),
            usage("d", "pg"),
            usage("d", "my"),
        ];
        accesses.extend([
            access("a", "orders", None, Read),
            access("b", "orders", None, Write),
            access("c", "orders", None, Write),
            access("d", "orders", None, Write),
            access("a", "stock", None, Read),
            access("c", "stock", None, Read),
            access("b", "stock", Some("wh"), Write),
        ]);
        t.datastores.accesses = accesses;
        t
    }

    /// (table, readers, writers, writer count) of the access lines of the services of one store.
    fn rows(t: &ServiceTopology) -> Vec<(String, String, String, i32)> {
        let mut out = Vec::new();
        super::rows(t, &single_store(t, &["a", "b", "c", "d"]), &mut out);
        out.into_iter()
            .filter(|l| l.kind == 11)
            .map(|l| (l.text, l.detail, l.file, l.flags))
            .collect()
    }

    #[test]
    fn readers_and_writers_per_table_with_the_writer_count() {
        let got = rows(&topology(vec![]));
        let row = |t: &str, r: &str, w: &str, n| (t.into(), r.into(), w.into(), n);
        assert_eq!(
            got,
            [
                row("orders", "a", "b, c", 2),
                row("wh.stock", "a, c", "b", 1),
            ],
            "d has two relational stores: its write is not counted; unnamed `stock` is `wh.stock`"
        );
    }

    #[test]
    fn the_input_order_does_not_matter() {
        let mut t = topology(vec![]);
        let straight = rows(&t);
        t.datastores.accesses.reverse();
        assert_eq!(rows(&t), straight);
    }

    #[test]
    fn a_table_with_one_writer_and_no_access_at_all_get_no_warning_and_no_line() {
        let mut t = topology(vec![]);
        t.datastores.accesses.retain(|a| a.table == "stock");
        assert!(rows(&t).iter().all(|r| r.3 <= 1));
        t.datastores.accesses.clear();
        assert!(rows(&t).is_empty());
    }
}
