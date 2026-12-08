use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn build_monolith_fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "package.json",
        r#"{"name":"shop","version":"1.0.0","scripts":{"start":"node dist/index.js"},"dependencies":{"pg":"^8.0.0"}}"#,
    );
    write(
        root,
        ".github/CODEOWNERS",
        "/src/billing/ @team-billing\n/src/shipping/ @team-shipping\n",
    );
    write(
        root,
        "src/billing/a/invoice.ts",
        "import { Client } from 'pg';\n\
         import { ledger } from '../b/ledger';\n\
         import { pack } from '../../shipping/a/pack';\n\
         export async function bill(c: Client) {\n\
           await c.query('INSERT INTO orders (id) VALUES (1)');\n\
           return ledger() + pack();\n\
         }\n",
    );
    write(
        root,
        "src/billing/b/ledger.ts",
        "import { bill } from '../a/invoice';\n\
         export function ledger() { return bill ? 1 : 0; }\n",
    );
    write(
        root,
        "src/shipping/a/pack.ts",
        "import { Client } from 'pg';\n\
         import { track } from '../b/track';\n\
         export async function load(c: Client) {\n\
           return c.query('SELECT id FROM orders');\n\
         }\n\
         export function pack() { return track(); }\n",
    );
    write(
        root,
        "src/shipping/b/track.ts",
        "import { pack } from '../a/pack';\n\
         export function track() { return pack ? 1 : 0; }\n",
    );
    dir
}

fn archguard(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_archguard"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn decompose_text_and_deterministic_json_and_emit_ops_round_trip_to_simulate() {
    let dir = build_monolith_fixture();
    let root = dir.path().to_str().unwrap();

    // Text output shows hypothesis note, signals, modularity Q, Conway, shared-table warning, sim.
    let text_out = archguard(&["decompose", root, "--depth", "1", "--weight-tables", "0.05"]);
    assert!(
        text_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&text_out.stderr)
    );
    let text = String::from_utf8(text_out.stdout).unwrap();
    assert!(text.contains("Structural hypotheses — not verified domain boundaries"));
    assert!(text.contains("Signals:"));
    assert!(text.contains("Modularity Q:"));
    assert!(text.contains("Conway's Law"));
    assert!(text.contains("Shared-table warnings"));
    assert!(text.contains("Full split simulation:"));

    // JSON output is byte-identical across 2 runs.
    let j1 = archguard(&["decompose", root, "--depth", "1", "--format", "json"]);
    let j2 = archguard(&["decompose", root, "--depth", "1", "--format", "json"]);
    assert!(j1.status.success());
    assert!(j2.status.success());
    assert_eq!(j1.stdout, j2.stdout, "JSON output must be byte-identical");
    let parsed: Value = serde_json::from_slice(&j1.stdout).unwrap();
    assert_eq!(parsed["kind"], "structural_hypothesis");
    assert_eq!(parsed["schema_version"], 1);

    // --emit-ops writes valid frozen SimOp JSON directly consumable by `archguard simulate`.
    let ops_file = dir.path().join("ops.json");
    let ops_str = ops_file.to_str().unwrap();
    let emit_out = archguard(&[
        "decompose",
        root,
        "--depth",
        "1",
        "--weight-tables",
        "0.05",
        "--emit-ops",
        ops_str,
    ]);
    assert!(
        emit_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&emit_out.stderr)
    );
    let ops_val: Value = serde_json::from_str(&fs::read_to_string(&ops_file).unwrap()).unwrap();
    assert!(ops_val.as_array().is_some_and(|a| !a.is_empty()));

    let sim_out = archguard(&["simulate", root, "--ops", ops_str, "--format", "json"]);
    assert!(
        sim_out.status.success(),
        "simulate stderr: {}",
        String::from_utf8_lossy(&sim_out.stderr)
    );
    let delta: Value = serde_json::from_slice(&sim_out.stdout).unwrap();
    assert!(delta["acd_before"].is_f64());
    assert!(delta["acd_after"].is_f64());
    assert!(delta["scc_count_before"].is_u64());
    assert!(delta["scc_count_after"].is_u64());
}

#[test]
fn decompose_rejects_foreign_format_unknown_cluster_and_honors_disable_flags() {
    let dir = build_monolith_fixture();
    let root = dir.path().to_str().unwrap();

    let bad_fmt = archguard(&["decompose", root, "--format", "mermaid"]);
    assert_eq!(bad_fmt.status.code(), Some(2));

    let bad_cluster = archguard(&["decompose", root, "--cluster", "bc-999"]);
    assert_eq!(bad_cluster.status.code(), Some(2));

    let disabled = archguard(&[
        "decompose",
        root,
        "--depth",
        "1",
        "--no-git",
        "--no-tables",
        "--no-ownership",
        "--format",
        "json",
    ]);
    assert!(disabled.status.success());
    let val: Value = serde_json::from_slice(&disabled.stdout).unwrap();
    let signals = val["signals"].as_array().unwrap();
    assert_eq!(signals[0]["effective_weight"], 1.0);
    for sig in signals.iter().take(4).skip(1) {
        assert_eq!(sig["status"], "disabled");
        assert_eq!(sig["effective_weight"], 0.0);
    }
}
