//! Which datastore engines hold tables; the one list the engine, desktop and report share.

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
}
