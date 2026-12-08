use std::fs;
use std::path::{Path, PathBuf};

use archguard_core::{CanonicalPath, DocLang};
use archguard_report::HtmlReportPayload;

use crate::config::load_config;
use crate::effective::analyze_run_quiet;
use crate::pipeline::Level;
use crate::share_report_html::share_report_html;

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

fn fixture_copy(name: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join(name);
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(name),
        &root,
    );
    (dir, root)
}

fn extract_payload(html: &str) -> HtmlReportPayload {
    let marker = "<script type=\"application/json\" id=\"archguard-data\">";
    let start = html.find(marker).expect("data island") + marker.len();
    let end = html[start..].find("</script>").expect("island end") + start;
    serde_json::from_str(&html[start..end]).expect("valid HtmlReportPayload JSON")
}

#[test]
fn py_layers_fixture_produces_deterministic_html_with_gaps_and_no_local_paths() {
    let (_dir, root) = fixture_copy("py-layers");
    let loaded = load_config(None, &root).expect("config");
    let run = analyze_run_quiet(&root, &loaded, Level::Module).expect("analysis");

    let html1 = share_report_html(&root, &run, DocLang::En).expect("html 1");
    let html2 = share_report_html(&root, &run, DocLang::En).expect("html 2");
    assert_eq!(
        html1, html2,
        "HTML report must be byte-identical across runs"
    );

    let payload = extract_payload(&html1);
    assert_eq!(payload.schema_version, 1);
    assert_eq!(payload.meta.project, "py-layers");
    assert_eq!(payload.meta.initial_lang, "en");
    assert!(payload.meta.revision.is_none());
    assert!(payload.meta.commit_date.is_none());
    assert!(
        payload
            .findings
            .iter()
            .any(|f| format!("{:?}", f.kind).contains("LayerViolation"))
    );
    assert!(
        payload
            .evidence_gaps
            .iter()
            .any(|g| g.code == "no_git_history")
    );
    assert!(
        payload
            .evidence_gaps
            .iter()
            .any(|g| g.code == "quality_not_imported")
    );
    assert!(
        payload
            .evidence_gaps
            .iter()
            .any(|g| g.code == "security_not_scanned")
    );
    assert!(
        !html1.contains(&*root.to_string_lossy()),
        "temp root path leaked into HTML"
    );
    if let Ok(canon) = root.canonical() {
        assert!(
            !html1.contains(&*canon.to_string_lossy()),
            "canonical temp root path leaked into HTML"
        );
    }
}

#[test]
fn compose_services_fixture_populates_services_and_respects_german_initial_lang() {
    let (_dir, root) = fixture_copy("compose-services");
    let loaded = load_config(None, &root).expect("config");
    let run = analyze_run_quiet(&root, &loaded, Level::Module).expect("analysis");

    let html = share_report_html(&root, &run, DocLang::De).expect("html");
    let payload = extract_payload(&html);
    assert_eq!(payload.meta.project, "compose-services");
    assert_eq!(payload.meta.initial_lang, "de");
    assert!(payload.services.present);
    let names: Vec<&str> = payload
        .services
        .services
        .iter()
        .map(|s| s.name.as_str())
        .collect();
    for expected in ["orders", "billing", "shipping"] {
        assert!(names.contains(&expected), "missing {expected} in {names:?}");
    }
    assert!(!html.contains(&*root.to_string_lossy()));
}

#[test]
fn connection_string_secret_and_temp_path_never_leak_into_html() {
    let (_dir, root) = fixture_copy("py-layers");
    let sentinel = "SuperSecretSentinel99";
    let appsettings = format!(
        "{{\n  \"ConnectionStrings\": {{\n    \"Default\": \"Server=db.internal;Database=app;User Id=svc;Password={sentinel};\"\n  }}\n}}\n"
    );
    fs::write(root.join("appsettings.json"), appsettings).expect("write appsettings.json");

    let loaded = load_config(None, &root).expect("config");
    let run = analyze_run_quiet(&root, &loaded, Level::Module).expect("analysis");
    let html = share_report_html(&root, &run, DocLang::En).expect("html");

    assert!(
        !html.contains(sentinel),
        "raw password sentinel leaked into HTML output!"
    );
    assert!(
        !html.contains(&*root.to_string_lossy()),
        "temp root path leaked into HTML output!"
    );
    if let Ok(canon) = root.canonical() {
        assert!(
            !html.contains(&*canon.to_string_lossy()),
            "canonical temp root path leaked into HTML output!"
        );
    }
    let payload = extract_payload(&html);
    let sec = payload
        .scans
        .security
        .expect("static configuration finding should surface under security scan");
    assert!(
        sec.configuration
            .iter()
            .any(|c| c.file.ends_with("appsettings.json") && c.key == "Password"),
        "expected sanitized Password configuration finding: {:?}",
        sec.configuration
    );
}
