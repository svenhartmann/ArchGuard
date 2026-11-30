//! Which datastore engines hold tables, whose tables belong to a datastore, and when two
//! schema names are the same table: the rules the engine, desktop and report share (ADR 0012).

use crate::services::ServiceDatastores;
use std::collections::BTreeMap;

/// Engines without tables; their usages never carry a table.
pub const ENGINES_WITHOUT_TABLES: [&str; 9] = [
    "mongodb",
    "redis",
    "cassandra",
    "elasticsearch",
    "neo4j",
    "couchdb",
    "memcached",
    "dynamodb",
    "cosmosdb",
];

/// True unless the engine is known to hold no tables; a missing or unknown engine has them.
pub fn engine_has_tables(engine: Option<&str>) -> bool {
    engine.is_none_or(|e| !ENGINES_WITHOUT_TABLES.contains(&e))
}

/// Indices of each service's relational usages: the one rule that decides whose tables and
/// accesses belong to a datastore (exactly one usage). A usage whose datastore is unknown
/// or has no detected engine counts as relational.
pub fn relational_usages(d: &ServiceDatastores) -> BTreeMap<&str, Vec<usize>> {
    let mut out: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, usage) in d.usages.iter().enumerate() {
        let node = d.nodes.iter().find(|n| n.id == usage.datastore);
        if engine_has_tables(node.and_then(|n| n.engine.as_deref())) {
            out.entry(&usage.service).or_default().push(i);
        }
    }
    out
}

/// Whether two schema names (`None`: unnamed) can be the same table: an unnamed side matches
/// any schema, two named schemas must be equal (spec E11 of sql-datastores).
pub fn schemas_match(a: Option<&str>, b: Option<&str>) -> bool {
    a.is_none() || b.is_none() || a == b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_listed_engines_have_no_tables() {
        assert!(engine_has_tables(None));
        assert!(engine_has_tables(Some("postgresql")));
        assert!(engine_has_tables(Some("h2")));
        for e in ENGINES_WITHOUT_TABLES {
            assert!(!engine_has_tables(Some(e)), "{e}");
        }
    }

    fn usage(service: &str, datastore: &str) -> crate::services::DatastoreUsage {
        crate::services::DatastoreUsage {
            service: service.into(),
            datastore: datastore.into(),
            database: None,
            evidence: vec![],
            tables: vec![],
        }
    }

    #[test]
    fn relational_usages_count_usages_and_treat_a_missing_engine_as_relational() {
        let node = |id: &str, engine: Option<&str>| crate::services::Datastore {
            id: id.into(),
            engine: engine.map(Into::into),
            service: None,
            host: None,
            port: None,
            evidence: vec![],
        };
        let nodes = vec![
            node("pg", Some("postgresql")),
            node("kv", Some("redis")),
            node("x", None),
        ];
        let usages = vec![
            usage("a", "pg"),
            usage("a", "pg"),
            usage("a", "kv"),
            usage("b", "x"),
            usage("c", "kv"),
            usage("d", "gone"),
        ];
        let d = ServiceDatastores {
            nodes,
            usages,
            ..Default::default()
        };
        let got = relational_usages(&d);
        assert_eq!(got["a"], [0, 1], "two usages of one datastore are two");
        assert_eq!(got["b"], [3]);
        assert_eq!(got["d"], [5], "an unknown datastore id has no engine");
        assert!(!got.contains_key("c"));
    }

    #[test]
    fn an_unnamed_schema_matches_any_two_named_ones_must_be_equal() {
        assert!(schemas_match(None, None) && schemas_match(None, Some("s")));
        assert!(schemas_match(Some("s"), None) && schemas_match(Some("s"), Some("s")));
        assert!(!schemas_match(Some("s"), Some("t")));
    }
}
