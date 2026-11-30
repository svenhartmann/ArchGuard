//! Every YAML reader of the services analysis stops at the shared flow limit (ticket 20).
use super::support::*;
use archguard_engine::analyze_services;

#[test]
fn a_compose_file_over_the_flow_limit_is_a_diagnostic() {
    let dir = pg_site(&[]);
    let deep = format!("x: {}{}\n", "[".repeat(10_001), "]".repeat(10_001));
    put(dir.path(), "extra/compose.yaml", &deep);
    let report = analyze_services(dir.path()).unwrap();
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.file == "extra/compose.yaml" && d.message.contains("`[` or `{`")),
        "{:?}",
        report.diagnostics
    );
}

fn cpu_services(deep: usize) -> f64 {
    let dir = pg_site(&[]);
    let text = format!("x: {}{}\n", "[".repeat(deep), "]".repeat(deep));
    for name in ["deploy.yaml", "compose.yaml", "src/main/resources/application.yml"] {
        put(dir.path(), &format!("extra/{name}"), &text);
    }
    crate::test_clock::fastest(3, || {
        analyze_services(dir.path()).unwrap();
    })
}

#[test]
fn yaml_over_the_flow_limit_costs_no_more_cpu_when_it_grows() {
    let small = cpu_services(20_000);
    let big = cpu_services(80_000);
    assert!(small >= 0.02, "small run too short: {small}");
    assert!(big / small < 8.0, "{small} -> {big}");
}
