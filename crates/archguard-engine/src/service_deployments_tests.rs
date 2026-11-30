// Unit tests of the deployment YAML reader (ticket 04): the flow-bracket count limit.
use super::service_deployments::yaml;
use archguard_core::ServiceTopology;

const LIMIT: usize = 10_000;
const REPEATS: usize = 40;
const MESSAGE: &str = "YAML deployment input could not be read within the safe file limits.";

fn run(text: &str) -> (usize, ServiceTopology) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("k.yaml"), text).unwrap();
    let mut report = ServiceTopology::default();
    (yaml(dir.path(), "k.yaml", &mut report).len(), report)
}

/// `n` flow brackets in a file that still parses fast.
fn brackets(n: usize) -> String {
    format!("a: [{}]\n", "[],".repeat(n - 1))
}

/// Nested quoted brackets: the form libyaml reads in quadratic time.
fn nested(n: usize) -> String {
    format!("a: {}1{}\n", "[x 'y, \"']\", ".repeat(n), "]".repeat(n))
}

fn best_of_three(text: &str) -> f64 {
    crate::test_clock::fastest(3, || {
        for _ in 0..REPEATS {
            run(text);
        }
    })
}

#[test]
fn a_file_over_the_bracket_limit_is_not_read_and_named() {
    let (documents, report) = run(&brackets(LIMIT + 2));
    assert_eq!(documents, 0);
    assert_eq!(report.diagnostics.len(), 1, "{:?}", report.diagnostics);
    assert_eq!(report.diagnostics[0].file, "k.yaml");
    assert_eq!(report.diagnostics[0].message, MESSAGE);
}

#[test]
fn a_file_just_under_the_limit_is_read() {
    let (documents, report) = run(&brackets(LIMIT));
    assert_eq!(documents, 1);
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
}

#[test]
fn a_normal_file_with_many_empty_mappings_is_read_as_before() {
    let mut text = String::from("services:\n");
    for i in 0..3_000 {
        text.push_str(&format!(
            "  s{i}:\n    image: x{i}\n    environment: {{}}\n    labels: {{a: b}}\n    command: [\"a\", \"b\"]\n"
        ));
    }
    let (documents, report) = run(&text);
    assert_eq!(documents, 1);
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
}

/// Below the limit libyaml is quadratic by itself (12x for 4x at 5 000 brackets), so the ratio is
/// measured above it: the count is linear and nothing is parsed.
#[test]
fn growth_above_the_limit_is_linear() {
    let (small, large) = (nested(LIMIT * 4), nested(LIMIT * 16));
    assert_eq!(run(&large).0, 0);
    let (small_s, large_s) = (best_of_three(&small), best_of_three(&large));
    let ratio = large_s / small_s.max(1e-9);
    eprintln!("RATIO deployments {ratio:.2} small {small_s:.4}s");
    assert!(small_s >= 0.02, "small run too short: {small_s}");
    assert!(ratio < 8.0, "ratio {ratio}");
}
