use std::fs;

use clap::Parser;

use crate::args::Cli;
use crate::output::{EXIT_OK, EXIT_USAGE};

#[test]
fn rules_list_and_explain_parse_and_return_expected_exit_codes() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("archguard.toml"),
        "[rules]\npacks = [\"microservice-autonomy@1\"]\n",
    )
    .unwrap();

    let list_cli = Cli::try_parse_from([
        "archguard",
        "--format",
        "json",
        "rules",
        "list",
        dir.path().to_str().unwrap(),
    ])
    .unwrap();
    assert_eq!(crate::run(&list_cli), EXIT_OK);

    let explain_pack = Cli::try_parse_from([
        "archguard",
        "rules",
        "explain",
        "microservice-autonomy",
        dir.path().to_str().unwrap(),
    ])
    .unwrap();
    assert_eq!(crate::run(&explain_pack), EXIT_OK);

    let explain_rule = Cli::try_parse_from([
        "archguard",
        "--format",
        "json",
        "rules",
        "explain",
        "microservice-autonomy/no-shared-table",
        dir.path().to_str().unwrap(),
    ])
    .unwrap();
    assert_eq!(crate::run(&explain_rule), EXIT_OK);

    let unknown = Cli::try_parse_from([
        "archguard",
        "rules",
        "explain",
        "does-not-exist",
        dir.path().to_str().unwrap(),
    ])
    .unwrap();
    assert_eq!(crate::run(&unknown), EXIT_USAGE);
}
