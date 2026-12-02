//! Shared call model and coverage across independent language backends.
use archguard_core::{CallAnalysis, CallAnalyzer, Config};
use archguard_extract::Lang;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

mod cpp_calls;
mod kotlin_calls;
mod memo;
mod painless_calls;
mod ruby_calls;
mod scala_calls;
mod swift_calls;
pub(crate) mod token_calls;

/// Enrich the import graph before any SCC, gate or metric is calculated.
/// Only compiler-resolved source relationships are projected; unsupported
/// languages and missing references remain explicit coverage limitations.
pub(crate) fn integrate_graph(
    root: &Path,
    files: &[archguard_extract::SourceFile],
    config: &Config,
    graph: &mut archguard_core::Graph,
) -> Result<(), archguard_core::ArchguardError> {
    integrate_graph_named(root, files, config, graph, None)
}

/// [`integrate_graph`] reusing the build's node names instead of extracting again.
pub(crate) fn integrate_graph_named(
    root: &Path,
    files: &[archguard_extract::SourceFile],
    config: &Config,
    graph: &mut archguard_core::Graph,
    names: Option<&crate::pipeline::SourceNames>,
) -> Result<(), archguard_core::ArchguardError> {
    let calls = analyze_calls_with_files(root, files, config);
    let crates = crate::semantic_crates::CrateDependencies::read(root, files, config);
    let declared = crate::semantic_crates::declared_only(&calls, &crates);
    let projected = declared.as_ref().map_or(&calls, |(kept, _)| kept);
    let projection =
        crate::semantic_graph::apply_semantic_dependencies(files, config, graph, projected, names)?;
    let mut diagnostics = calls.diagnostics;
    if let Some((_, left_out)) = declared {
        diagnostics.push(format!(
            "{left_out} Rust calls, type uses and supertypes reach a workspace crate the caller's manifest does not declare (through a re-export); their import edge stands for them."
        ));
    }
    if projection.skipped_project_calls > 0
        || projection.skipped_supertypes > 0
        || projection.skipped_type_uses > 0
    {
        diagnostics.push(format!(
            "{} project calls and {} supertype relationships could not be mapped to unique source files; no dependency was invented.",
            projection.skipped_project_calls, projection.skipped_supertypes
        ));
    }
    if projection.skipped_type_uses > 0 {
        diagnostics.push(format!(
            "{} resolved type uses have ambiguous source-file mappings and were not projected.",
            projection.skipped_type_uses
        ));
    }
    let status = if calls.status == "ready"
        && (projection.skipped_project_calls > 0
            || projection.skipped_supertypes > 0
            || projection.skipped_type_uses > 0)
    {
        "partial".to_string()
    } else {
        calls.status
    };
    graph.semantic = Some(archguard_core::SemanticDependencyCoverage {
        status,
        analyzers: calls.analyzers,
        projected_calls: projection.projected_calls,
        projected_supertypes: projection.projected_supertypes,
        projected_type_uses: projection.projected_type_uses,
        skipped_type_uses: projection.skipped_type_uses,
        skipped_project_calls: projection.skipped_project_calls,
        diagnostics,
    });
    Ok(())
}

/// Detect source languages once and combine independently reported providers.
/// Unavailable or partial providers remain explicit coverage gaps, not clean call graphs.
/// Reuses the last result for `root` while configuration and sources are
/// unchanged (`memo`).
pub fn analyze_calls(root: &Path, config: &Config) -> CallAnalysis {
    match crate::pipeline::walk_files(root, config) {
        Ok(files) => analyze_calls_with_files(root, &files, config),
        Err(error) => CallAnalysis {
            status: "unavailable".into(),
            java_release: 0,
            diagnostics: vec![error.to_string()],
            ..Default::default()
        },
    }
}

fn analyze_calls_with_files(
    root: &Path,
    files: &[archguard_extract::SourceFile],
    config: &Config,
) -> CallAnalysis {
    let ctx = format!("{:?}", semantic_fingerprints_for(root, config, files));
    memo::cached_for(root, Some(files), config, &ctx, || {
        compute_calls(root, files, config)
    })
}

#[cfg(test)]
fn contexts(root: &Path, config: &Config) -> String {
    format!("{:?}", semantic_fingerprints(root, config))
}

#[tracing::instrument(skip_all)]
fn compute_calls(
    root: &Path,
    files: &[archguard_extract::SourceFile],
    config: &Config,
) -> CallAnalysis {
    let mut counts = BTreeMap::new();
    for file in files {
        *counts.entry(file.lang).or_insert(0usize) += 1;
    }
    let script_counts = [
        ("typescript", *counts.get(&Lang::Ts).unwrap_or(&0)),
        ("javascript", *counts.get(&Lang::Js).unwrap_or(&0)),
    ];
    let mut jobs = Vec::new();
    let mut typescript_analyzed = false;
    for (lang, count) in counts {
        let script = matches!(lang, Lang::Ts | Lang::Js);
        if script && std::mem::replace(&mut typescript_analyzed, true) {
            continue;
        }
        jobs.push((lang, count, script));
    }
    let reports = std::thread::scope(|scope| {
        let painless = scope.spawn(|| painless_calls::analyze_painless_calls(root, config));
        let handles: Vec<_> = jobs
            .iter()
            .map(|&(lang, count, script)| {
                let script_counts = &script_counts;
                scope.spawn(move || {
                    run_backend_job(lang, count, script, script_counts, root, config)
                })
            })
            .collect();
        let mut out: Vec<_> = handles
            .into_iter()
            .map(|h| h.join().expect("semantic backend thread panicked"))
            .collect();
        out.push((
            "painless",
            painless.join().expect("painless backend thread panicked"),
        ));
        out
    });
    combine(reports)
}

fn run_backend_job(
    lang: Lang,
    count: usize,
    script: bool,
    script_counts: &[(&str, usize); 2],
    root: &Path,
    config: &Config,
) -> (&'static str, CallAnalysis) {
    let mut report = backend_report(lang, root, config);
    if report.status == "unavailable" {
        mark_unavailable(&mut report, lang, count, script_counts, config);
    }
    let label = if script {
        "typescript"
    } else {
        language_name(lang)
    };
    (label, report)
}

/// The call analysis of one language's backend; JavaScript is analysed with
/// TypeScript.
pub(crate) fn backend_report(lang: Lang, root: &Path, config: &Config) -> CallAnalysis {
    match lang {
        Lang::Java => crate::java_calls::analyze_java_calls(root, config),
        Lang::CSharp => crate::csharp_calls::analyze_csharp_calls(root, config),
        Lang::Go => crate::go_calls::analyze_go_calls(root, config),
        Lang::Rust => crate::rust_calls::analyze_rust_calls(root, config),
        Lang::Py => crate::python_calls::analyze_python_calls(root, config),
        Lang::Php => crate::php_calls::analyze_php_calls(root, config),
        Lang::Ts | Lang::Js => crate::typescript_calls::analyze_typescript_calls(root, config),
        Lang::Kotlin => kotlin_calls::analyze_kotlin_calls(root, config),
        Lang::Cpp => cpp_calls::analyze_cpp_calls(root, config),
        Lang::Swift => swift_calls::analyze_swift_calls(root, config),
        Lang::Ruby => ruby_calls::analyze_ruby_calls(root, config),
        Lang::Scala => scala_calls::analyze_scala_calls(root, config),
    }
}

/// An unavailable backend still reports how many files it would have
/// covered; TypeScript and JavaScript each as their own analyzer.
fn mark_unavailable(
    report: &mut CallAnalysis,
    lang: Lang,
    count: usize,
    script_counts: &[(&str, usize); 2],
    config: &Config,
) {
    let script = matches!(lang, Lang::Ts | Lang::Js);
    if report.files == 0 {
        report.files = if script {
            script_counts.iter().map(|(_, count)| count).sum()
        } else {
            count
        };
        if report.analyzers.len() == 1 {
            report.analyzers[0].files = count;
        }
    }
    if script {
        report.analyzers = script_counts
            .iter()
            .filter(|(_, count)| *count > 0)
            .map(|(language, count)| archguard_core::CallAnalyzer {
                language: (*language).into(),
                backend: "typescript".into(),
                status: "unavailable".into(),
                files: *count,
                version: None,
                project: config.semantic.typescript.project.clone(),
                diagnostics: report.diagnostics.clone(),
            })
            .collect();
    }
}

/// The language name of call analyzers and their reports.
pub(crate) fn language_name(lang: Lang) -> &'static str {
    match lang {
        Lang::Java => "java",
        Lang::CSharp => "csharp",
        Lang::Ts => "typescript",
        Lang::Js => "javascript",
        Lang::Py => "python",
        Lang::Rust => "rust",
        Lang::Php => "php",
        Lang::Go => "go",
        Lang::Kotlin => "kotlin",
        Lang::Cpp => "cpp",
        Lang::Swift => "swift",
        Lang::Ruby => "ruby",
        Lang::Scala => "scala",
    }
}

/// Live reports also invalidate on project settings and reference changes,
/// even when every source file and import edge remains identical.
/// Skips language fingerprinters for languages absent from the walked source set.
pub fn semantic_fingerprints(root: &Path, config: &Config) -> Vec<Result<[u8; 32], String>> {
    match crate::pipeline::walk_files(root, config) {
        Ok(files) => semantic_fingerprints_for(root, config, &files),
        Err(_) => vec![
            crate::java_calls::java_calls_fingerprint(root, config),
            crate::csharp_calls::csharp_calls_fingerprint(root, config),
            crate::typescript_calls::typescript_calls_fingerprint(root, config),
            crate::go_calls::go_calls_fingerprint(root, config),
            painless_calls::painless_calls_fingerprint(root, config),
        ],
    }
}

fn semantic_fingerprints_for(
    root: &Path,
    config: &Config,
    files: &[archguard_extract::SourceFile],
) -> Vec<Result<[u8; 32], String>> {
    let has = |lang| files.iter().any(|f| f.lang == lang);
    let absent = || Ok([0u8; 32]);
    vec![
        if has(Lang::Java) {
            crate::java_calls::java_calls_fingerprint(root, config)
        } else {
            absent()
        },
        if has(Lang::CSharp) {
            crate::csharp_calls::csharp_calls_fingerprint(root, config)
        } else {
            absent()
        },
        if has(Lang::Ts) || has(Lang::Js) {
            crate::typescript_calls::typescript_calls_fingerprint(root, config)
        } else {
            absent()
        },
        if has(Lang::Go) {
            crate::go_calls::go_calls_fingerprint(root, config)
        } else {
            absent()
        },
        painless_calls::painless_calls_fingerprint(root, config),
    ]
}

/// The class and method ids of the Java report.
fn java_ids(reports: &[(&str, CallAnalysis)]) -> HashSet<String> {
    reports
        .iter()
        .filter(|(language, _)| *language == "java")
        .flat_map(|(_, r)| {
            r.classes
                .iter()
                .map(|c| &c.id)
                .chain(r.methods.iter().map(|m| &m.id))
        })
        .cloned()
        .collect()
}

/// Keep legacy Java identities, also where Kotlin calls name a Java class.
/// All additional providers have a stable language prefix, independent of
/// which other providers are available.
fn identity<'a>(language: &'a str, java_ids: &'a HashSet<String>) -> impl Fn(&str) -> String + 'a {
    move |value| {
        if language == "java" || (language == "kotlin" && java_ids.contains(value)) {
            value.to_owned()
        } else {
            format!("{language}:{value}")
        }
    }
}

fn combine(reports: Vec<(&str, CallAnalysis)>) -> CallAnalysis {
    let mut result = CallAnalysis {
        java_release: 0,
        ..Default::default()
    };
    let java_ids = java_ids(&reports);
    let mut complete = true;
    let mut usable = false;
    for (language, mut report) in reports {
        if report.status == "not_applicable" {
            continue;
        }
        complete &= report.status == "ready";
        usable |= matches!(report.status.as_str(), "ready" | "partial");
        result.files += report.files;
        if language == "java" {
            result.java_release = report.java_release;
        }
        if report.analyzers.is_empty() {
            report.analyzers.push(CallAnalyzer {
                language: language.into(),
                backend: if language == "java" {
                    "javac"
                } else if language == "csharp" {
                    "roslyn"
                } else {
                    "none"
                }
                .into(),
                status: report.status.clone(),
                files: report.files,
                version: None,
                project: None,
                diagnostics: report.diagnostics.clone(),
            });
        }
        let identity = identity(language, &java_ids);
        for class in &mut report.classes {
            class.language.get_or_insert_with(|| language.into());
        }
        report.reidentify(&identity);
        if let Some(details) = report.details {
            let combined = result.details.get_or_insert_with(Default::default);
            combined.enumeration_complete = Some(
                combined.enumeration_complete.unwrap_or(true)
                    && details.enumeration_complete == Some(true),
            );
            combined.method_metrics.extend(details.method_metrics);
            combined.inheritance.extend(details.inheritance);
            combined.type_uses.extend(details.type_uses);
            combined.class_states.extend(details.class_states);
        }
        result.analyzers.extend(report.analyzers);
        result.classes.extend(report.classes);
        result.methods.extend(report.methods);
        result.calls.extend(report.calls);
        result.diagnostics.extend(
            report
                .diagnostics
                .into_iter()
                .map(|message| format!("{language}: {message}")),
        );
    }
    result.status = if result.analyzers.is_empty() {
        "not_applicable"
    } else if complete {
        "ready"
    } else if usable {
        "partial"
    } else {
        "unavailable"
    }
    .into();
    let cohesion = crate::class_cohesion(&result);
    if let Some(details) = &mut result.details {
        details.cohesion = cohesion;
    }
    result
}

#[cfg(test)]
mod tests {
    /// The Java scanner reads the compiler release from pom.xml, which is no
    /// source file: a changed build context runs the kept analysis again.
    #[test]
    fn a_changed_build_context_runs_the_kept_analysis_again() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("src/main/java/p")).unwrap();
        std::fs::write(
            dir.path().join("src/main/java/p/A.java"),
            "package p;\nclass A {}\n",
        )
        .unwrap();
        let pom = |release: u32| {
            format!(
                "<project><properties><maven.compiler.release>{release}</maven.compiler.release></properties></project>"
            )
        };
        std::fs::write(dir.path().join("pom.xml"), pom(8)).unwrap();
        let config = Config::default();
        let runs = std::cell::Cell::new(0);
        let compute = || {
            runs.set(runs.get() + 1);
            CallAnalysis {
                status: "complete".into(),
                ..Default::default()
            }
        };
        let run = || memo::cached(dir.path(), &config, &contexts(dir.path(), &config), compute);
        run();
        run();
        assert_eq!(runs.get(), 1, "an unchanged project is analysed once");
        std::fs::write(dir.path().join("pom.xml"), pom(11)).unwrap();
        run();
        assert_eq!(runs.get(), 2, "pom.xml is part of the key");
    }

    use super::*;
    fn report(language: &str, status: &str) -> CallAnalysis {
        serde_json::from_value(serde_json::json!({
            "status":status,"java_release":if language=="java" {21} else {0},"files":1,
            "analyzers":[{"language":language,"backend":"compiler","status":status,"files":1,"version":null,"project":null,"diagnostics":[]}],
            "classes":[{"id":"p.A","name":"p.A","package":"p","file":"A","graph_node":"p/A","line":1,"kind":"class","supertypes":["p.Base"],"supertype_sites":[{"target":"p.Base","file":"A","line":1}]}],
            "methods":[{"id":"p.A#run()","class_id":"p.A","name":"run","signature":"run()","file":"A","line":2,"is_static":false}],
            "calls":[{"from_class":"p.A","from_method":"p.A#run()","to_class":"p.A","to_method":"p.A#run()","target_label":"run()","dispatch":"instance","resolution":"project","file":"A","line":2,"column":10,"code":"a.run()"}],"diagnostics":[]
        })).unwrap()
    }
    #[test]
    fn mixed_languages_keep_identity_edges_evidence_and_independent_coverage() {
        let result = combine(vec![
            ("java", report("java", "ready")),
            ("csharp", report("csharp", "partial")),
        ]);
        assert_eq!(result.status, "partial");
        assert_eq!(result.files, 2);
        assert_eq!(result.analyzers.len(), 2);
        assert_eq!(result.classes[0].id, "p.A");
        assert_eq!(result.classes[1].id, "csharp:p.A");
        assert_eq!(result.classes[1].name, "p.A");
        assert_eq!(result.classes[1].supertypes, ["csharp:p.Base"]);
        assert_eq!(
            result.classes[1].supertype_sites.as_ref().unwrap()[0].target,
            "csharp:p.Base"
        );
        assert_eq!(result.methods[1].class_id, result.classes[1].id);
        assert_eq!(
            result.calls[1].to_method.as_ref().unwrap(),
            &result.methods[1].id
        );
        assert_eq!(result.calls[1].code, "a.run()");
        assert_eq!(result.classes[1].language.as_deref(), Some("csharp"));
        assert_eq!(
            combine(vec![("csharp", report("csharp", "partial"))]).classes[0].id,
            result.classes[1].id,
            "IDs stay stable when another language is added"
        );
    }
    #[test]
    fn missing_backend_never_reports_complete_coverage() {
        let missing = CallAnalysis {
            status: "unavailable".into(),
            files: 3,
            java_release: 0,
            diagnostics: vec!["No semantic backend".into()],
            ..Default::default()
        };
        assert_eq!(
            combine(vec![("python", missing.clone())]).status,
            "unavailable"
        );
        assert_eq!(combine(vec![]).status, "not_applicable");
        let result = combine(vec![("java", report("java", "ready")), ("python", missing)]);
        assert_eq!(result.status, "partial");
        assert_eq!(result.files, 4);
        assert_eq!(result.analyzers[1].language, "python");
        assert_eq!(result.analyzers[1].status, "unavailable");
        assert_eq!(result.analyzers[1].files, 3);
    }
}
