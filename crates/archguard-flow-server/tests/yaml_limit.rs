//! A YAML file over the flow limit is not read by the Oathkeeper reader (ticket 20).

use archguard_flow_server::ui_flow_go;

#[path = "../../archguard-engine/tests/support/test_clock.rs"]
mod test_clock;

fn site(deep: usize) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let keys = "# authenticators authorizer match\n";
    let text = format!("{keys}x: {}{}\n", "[".repeat(deep), "]".repeat(deep));
    std::fs::write(dir.path().join("rules.yaml"), text).unwrap();
    // Linear padding keeps the run above the clock's noise once the deep file is skipped.
    for i in 0..4 {
        let pad = format!("{keys}x: 1\n{}", "# x\n".repeat(200_000));
        std::fs::write(dir.path().join(format!("pad{i}.yaml")), pad).unwrap();
    }
    std::fs::write(dir.path().join("go.mod"), "module m\n").unwrap();
    dir
}

fn cpu_oathkeeper(deep: usize) -> f64 {
    let dir = site(deep);
    test_clock::fastest(3, || {
        ui_flow_go::extract(dir.path());
    })
}

#[test]
fn oathkeeper_yaml_over_the_flow_limit_is_a_note() {
    let flow = ui_flow_go::extract(site(10_001).path());
    assert!(
        flow.diagnostics.iter().any(|d| d.file == "rules.yaml"),
        "{:?}",
        flow.diagnostics
    );
}

#[test]
fn oathkeeper_yaml_over_the_flow_limit_costs_no_more_cpu_when_it_grows() {
    let small = cpu_oathkeeper(20_000);
    let big = cpu_oathkeeper(80_000);
    assert!(small >= 0.02, "small run too short: {small}");
    assert!(big / small < 8.0, "{small} -> {big}");
}
