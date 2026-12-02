//! A YAML definition file with more `[`/`{` bytes than the shared limit is not handed to libyaml,
//! whose cost on nested flow collections grows quadratically (ticket 20).
use archguard_core::ServiceTopology;
use archguard_flow_common::support::Discovery;
use std::path::Path;

use archguard_test_support::test_clock;

/// CPU seconds to analyze a definition file with `deep` nested `[`, plus `pad` bytes of comments
/// (the pad keeps the run above the clock's noise once the parse is skipped).
fn cpu(deep: usize, pad: usize) -> f64 {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("elasticsearch")).unwrap();
    let text = format!(
        "mappings: {}{}\n{}",
        "[".repeat(deep),
        "]".repeat(deep),
        "# x\n".repeat(pad / 4)
    );
    std::fs::write(dir.path().join("elasticsearch/m.yaml"), text).unwrap();
    let mut report = ServiceTopology::default();
    let discovery = Discovery::new(dir.path(), &mut report).expect("discovery");
    let read = |_: &Path, p: &Path| std::fs::read_to_string(p).ok();
    let seconds = test_clock::fastest(3, || {
        let mut out = ServiceTopology::default();
        archguard_search::analyze(dir.path(), &discovery, &read, &mut out);
        assert!(
            out.diagnostics
                .iter()
                .any(|d| d.file == "elasticsearch/m.yaml")
        );
    });
    drop(report);
    seconds
}

#[test]
fn a_definition_file_over_the_flow_limit_costs_linear_cpu() {
    let small = cpu(20_000, 2 << 20);
    let big = cpu(80_000, 8 << 20);
    assert!(small >= 0.02, "small run too short: {small}");
    assert!(big / small < 8.0, "{small} -> {big}");
}
