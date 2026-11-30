//! Growth of the Python and PHP helpers: 4x the input must cost less than 8x CPU time.
#[path = "../../archguard-engine/tests/support/test_clock.rs"]
mod test_clock;

use archguard_flow_common::{lang_php, lang_python};

fn assert_linear(label: &str, input: impl Fn(usize) -> String, run: impl Fn(&str)) {
    let (small, large) = (input(1_500), input(6_000));
    let t_small = test_clock::fastest(3, || run(&small));
    let t_large = test_clock::fastest(3, || run(&large));
    assert!(t_small >= 0.020, "{label}: small run {t_small}s is below 20 ms");
    let ratio = t_large / t_small;
    eprintln!("{label}: ratio {ratio:.1} ({t_small:.3}s -> {t_large:.3}s)");
    assert!(ratio < 8.0, "{label}: 4x input cost {ratio:.1}x CPU time");
}

#[test]
fn python_imports_grow_linearly() {
    assert_linear(
        "imports",
        |n| "import x\n".repeat(n),
        |s| {
            assert_eq!(lang_python::imports(&lang_python::mask(s)).len(), s.lines().count());
        },
    );
}

#[test]
fn python_top_level_classes_grow_linearly() {
    assert_linear(
        "defs top level",
        |n| "class C(Base):\n    x = 1\n".repeat(n),
        |s| {
            assert!(lang_python::defs(&lang_python::mask(s)).iter().all(|d| d.parent.is_none()));
        },
    );
}

#[test]
fn python_nested_defs_grow_linearly() {
    assert_linear(
        "defs nested",
        |n| "class C(Base):\n    def m(self):\n        pass\n".repeat(n / 2),
        |s| {
            let defs = lang_python::defs(&lang_python::mask(s));
            assert!(defs.iter().filter(|d| d.parent.is_some()).count() * 2 == defs.len());
        },
    );
}

#[test]
fn php_uses_grow_linearly() {
    assert_linear(
        "php uses",
        |n| (0..n).fold("<?php\n".to_string(), |s, i| s + &format!("use A\\B{i};\n")),
        |s| {
            assert_eq!(lang_php::uses(&lang_php::mask(s)).len(), s.lines().count() - 1);
        },
    );
}
