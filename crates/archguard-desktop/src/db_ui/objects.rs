//! Table details (schema, columns, foreign keys) and the SQL objects of a datastore, as view lines.

use std::collections::HashSet;

use archguard_engine::core::ServiceTopology;

use super::relational::{Line, Table};

/// The toggle key of a table: its service and name.
pub fn key(service: &str, name: &str) -> String {
    format!("{service}\u{1}{name}")
}

/// The line of `table` and, when it has columns or keys, its detail (only if it is open).
pub fn table_rows(
    _t: &ServiceTopology,
    _service: &str,
    _table: &Table,
    _open: &HashSet<String>,
    _out: &mut Vec<Line>,
) {
}

/// The objects of `services` grouped by kind; empty groups are left out.
pub fn object_rows(_t: &ServiceTopology, _services: &[&str], _out: &mut Vec<Line>) {}

#[cfg(test)]
mod tests {
    use archguard_engine::core::{
        Datastore, DatastoreUsage, DbObject, DbObjectKind, Service, ServiceEvidence, ServiceTable,
        TableColumn, TableForeignKey,
    };

    use super::*;
    use crate::db_ui::model::Engine;
    use crate::db_ui::relational::lines;

    const SVC: &str = "c::orders";

    fn col(name: &str, ty: &str, nullable: bool) -> TableColumn {
        TableColumn {
            name: name.into(),
            data_type: ty.into(),
            nullable,
        }
    }

    fn object(kind: DbObjectKind, name: &str, tables: &[&str]) -> DbObject {
        DbObject {
            service: SVC.into(),
            kind,
            schema: None,
            name: name.into(),
            tables: tables.iter().map(|t| t.to_string()).collect(),
            evidence: vec![ServiceEvidence {
                file: "db/schema.sql".into(),
                pointer: String::new(),
                line: Some(12),
                description: String::new(),
            }],
        }
    }

    fn topology() -> ServiceTopology {
        let mut t = ServiceTopology {
            services: vec![Service {
                id: SVC.into(),
                name: "orders".into(),
                compose_file: "compose.yaml".into(),
                build_context: None,
                networks: vec![],
                profiles: vec![],
                project: None,
            }],
            ..Default::default()
        };
        t.datastores.nodes = vec![Datastore {
            id: "pg".into(),
            engine: Some("postgresql".into()),
            service: None,
            host: None,
            port: None,
            evidence: vec![],
        }];
        t.datastores.usages = vec![DatastoreUsage {
            service: SVC.into(),
            datastore: "pg".into(),
            database: None,
            evidence: vec![],
            tables: vec!["orders".into(), "plain".into()],
        }];
        t.datastores.tables = vec![
            ServiceTable {
                service: SVC.into(),
                name: "orders".into(),
                schema: Some("shop".into()),
                columns: vec![col("id", "bigint", false), col("note", "text", true)],
                primary_key: vec!["id".into()],
                foreign_keys: vec![TableForeignKey {
                    columns: vec!["customer_id".into()],
                    referred_schema: Some("shop".into()),
                    referred_table: "customers".into(),
                    referred_columns: vec!["id".into()],
                }],
                evidence: vec![],
            },
            ServiceTable {
                service: SVC.into(),
                name: "plain".into(),
                ..Default::default()
            },
        ];
        t.datastores.objects = vec![
            object(DbObjectKind::Index, "ix_b", &["orders"]),
            object(DbObjectKind::View, "v_a", &["orders"]),
            object(DbObjectKind::Trigger, "tr", &["orders"]),
            object(DbObjectKind::Index, "ix_c", &["orders"]),
        ];
        t
    }

    fn table(name: &str) -> Table {
        Table {
            name: name.into(),
            file: "db/schema.sql".into(),
            line: 3,
            clickable: true,
        }
    }

    fn rows(t: &ServiceTopology, name: &str, open: bool) -> Vec<Line> {
        let set: HashSet<String> = open.then(|| key(SVC, name)).into_iter().collect();
        let mut out = Vec::new();
        table_rows(t, SVC, &table(name), &set, &mut out);
        out
    }

    fn kinds(l: &[Line]) -> Vec<i32> {
        l.iter().map(|l| l.kind).collect()
    }

    #[test]
    fn an_open_table_lists_schema_columns_with_marks_and_foreign_keys() {
        let l = rows(&topology(), "orders", true);
        assert_eq!(kinds(&l), [2, 6, 7, 7, 8]);
        assert!(l[0].expandable && l[0].open);
        assert_eq!(l[0].key, key(SVC, "orders"));
        assert_eq!(l[1].text, "shop");
        assert_eq!(
            (l[2].text.as_str(), l[2].detail.as_str(), l[2].flags),
            ("id", "bigint", 1)
        );
        assert_eq!(
            (l[3].text.as_str(), l[3].detail.as_str(), l[3].flags),
            ("note", "text", 2)
        );
        assert_eq!(l[4].text, "customer_id → shop.customers(id)");
    }

    #[test]
    fn a_closed_table_is_one_expandable_line_with_its_evidence() {
        let l = rows(&topology(), "orders", false);
        assert_eq!(kinds(&l), [2]);
        assert!(l[0].expandable && !l[0].open);
        assert_eq!(
            (l[0].file.as_str(), l[0].line, l[0].clickable),
            ("db/schema.sql", 3, true)
        );
    }

    #[test]
    fn a_table_without_columns_stays_as_before() {
        for open in [false, true] {
            let l = rows(&topology(), "plain", open);
            assert_eq!(kinds(&l), [2]);
            assert!(!l[0].expandable && !l[0].open);
        }
    }

    #[test]
    fn objects_are_grouped_by_kind_with_counts_and_empty_groups_are_absent() {
        let mut out = Vec::new();
        object_rows(&topology(), &[SVC], &mut out);
        assert_eq!(kinds(&out), [9, 10, 9, 10, 10, 9, 10]);
        let heads: Vec<_> = out
            .iter()
            .filter(|l| l.kind == 9)
            .map(|l| (l.text.as_str(), l.flags))
            .collect();
        assert_eq!(heads, [("view", 1), ("index", 2), ("trigger", 1)]);
        assert_eq!(out[1].text, "v_a");
        assert_eq!(out[1].detail, "orders");
        assert_eq!(
            (out[1].file.as_str(), out[1].line, out[1].clickable),
            ("db/schema.sql", 12, true)
        );
        let mut none = Vec::new();
        object_rows(&topology(), &["c::other"], &mut none);
        assert!(none.is_empty());
    }

    #[test]
    fn the_datastore_lines_end_with_the_objects_of_its_services() {
        let e = Engine {
            name: "postgresql".into(),
            count: 1,
            orphan: false,
        };
        let open: HashSet<String> = [key(SVC, "orders")].into();
        let l = lines(&topology(), &e, &open);
        assert_eq!(kinds(&l), [0, 1, 2, 6, 7, 7, 8, 2, 9, 10, 9, 10, 10, 9, 10]);
    }
}
