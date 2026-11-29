//! Per table of a datastore: the services that read it and the services that write it (ADR 0012).
//! Read from `ServiceDatastores.accesses`; nothing is recomputed.

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use archguard_engine::core::{
        AccessMode, Datastore, DatastoreUsage, Service, ServiceTopology, TableAccess,
    };

    use crate::db_ui::model::Engine;
    use crate::db_ui::relational::lines;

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

    /// (table, readers, writers, writer count) of the access lines of the `postgresql` block.
    fn rows(t: &ServiceTopology) -> Vec<(String, String, String, i32)> {
        let pg = Engine {
            name: "postgresql".into(),
            count: 1,
            orphan: false,
        };
        lines(t, &pg, &HashSet::new())
            .into_iter()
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
                row("stock", "a, c", "", 0),
                row("wh.stock", "", "b", 1),
            ],
            "d has two relational stores: its write is not counted"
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
