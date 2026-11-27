/// Guard: every `tests/*.rs` is a `mod` of this binary or its own `[[test]]` in Cargo.toml.
#[test]
fn every_test_file_is_registered() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = std::fs::read_to_string(dir.join("Cargo.toml")).unwrap();
    let all = include_str!("all.rs");
    let mut missing = Vec::new();
    for entry in std::fs::read_dir(dir.join("tests")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let name = path.file_name().unwrap().to_str().unwrap();
        let stem = path.file_stem().unwrap().to_str().unwrap();
        let own_binary = manifest.contains(&format!("path = \"tests/{name}\""));
        let is_mod = all.lines().any(|l| l.trim() == format!("mod {stem};"));
        if name != "all.rs" && !own_binary && !is_mod {
            missing.push(name.to_string());
        }
    }
    missing.sort();
    assert!(missing.is_empty(), "not registered in tests/all.rs: {missing:?}");
}
