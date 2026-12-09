use std::path::PathBuf;

use archguard_core::{
    ArchguardError, CallAnalysis, CallAnalyzer, CallClass, CallMethod, Config, SymbolExposure,
};

use crate::dead_code::{analyze_dead_code, analyze_dead_code_with_calls};

fn fixture_root(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

#[test]
fn fixture_dead_code_screens_python_app_with_routes_events_overrides_and_entry_points() {
    let root = fixture_root("fixtures/deep-analysis/dead-code/python-app");
    let mut config = Config::default();
    config.review.entry_points.push("cli_entry.py".into());

    let report = analyze_dead_code(&root, &config).expect("dead-code report");

    let internal_names: Vec<&str> = report
        .internal_unreferenced
        .iter()
        .map(|s| s.name.as_str())
        .collect();
    let exported_names: Vec<&str> = report
        .exported_unreferenced
        .iter()
        .map(|s| s.name.as_str())
        .collect();

    // Unreferenced internal helpers and internal class are reported.
    for expected in [
        "_orphan_format",
        "_UnusedInternalCache",
        "_purge",
        "_dead_route_helper",
        "_dead_event_helper",
    ] {
        assert!(
            internal_names.contains(&expected),
            "expected internal unreferenced {expected:?}, got {internal_names:?}"
        );
    }

    // Referenced helpers, constructors, overrides, routes, events, main, entry points, tests excluded.
    for excluded in [
        "_used_format",
        "_active_helper",
        "ConsoleGreeter",
        "Greeter",
        "greet",
        "__init__",
        "list_orders",
        "OrderPaidHandler",
        "handle",
        "main",
        "configured_entry_fn",
        "test_greeter",
    ] {
        assert!(
            !internal_names.contains(&excluded),
            "{excluded:?} should not be in internal_unreferenced: {internal_names:?}"
        );
    }

    // Unreferenced public/exported symbols are separated into exported_unreferenced.
    for expected in ["ExportedUtility", "public_api", "exported_standalone"] {
        assert!(
            exported_names.contains(&expected),
            "expected exported unreferenced {expected:?}, got {exported_names:?}"
        );
    }
    for excluded in [
        "list_orders",
        "OrderPaidHandler",
        "handle",
        "ConsoleGreeter",
        "Greeter",
        "main",
        "configured_entry_fn",
    ] {
        assert!(
            !exported_names.contains(&excluded),
            "{excluded:?} should not be in exported_unreferenced: {exported_names:?}"
        );
    }

    assert!(
        report
            .internal_unreferenced
            .iter()
            .all(|s| s.exposure == SymbolExposure::Internal && s.line > 0 && !s.file.is_empty())
    );
    assert!(
        report
            .exported_unreferenced
            .iter()
            .all(|s| s.exposure == SymbolExposure::Exported && s.line > 0 && !s.file.is_empty())
    );
    assert!(
        report.excluded_entry_points >= 5,
        "expected excluded entry points, got {}",
        report.excluded_entry_points
    );

    let py = report
        .language_coverage
        .iter()
        .find(|c| c.language == "python")
        .expect("python language coverage");
    assert_eq!(py.status, "partial");
    assert!(py.measured);
    assert!(py.total_symbols >= 10);

    let disclaimer = report.limitations.join(" ").to_ascii_lowercase();
    assert!(disclaimer.contains("reflection"), "{disclaimer}");
    assert!(disclaimer.contains("dynamic dispatch"), "{disclaimer}");
}

#[test]
fn analyze_dead_code_with_calls_reuses_calls_and_collects_http_and_event_handlers() {
    let dir = tempfile::tempdir().unwrap();
    let api_dir = dir.path().join("src/Api");
    std::fs::create_dir_all(&api_dir).unwrap();
    std::fs::write(api_dir.join("Api.csproj"), "<Project />").unwrap();
    std::fs::write(
        api_dir.join("OrdersController.cs"),
        "[ApiController]\n[Route(\"api/orders\")]\npublic class OrdersController : ControllerBase\n{\n    [HttpGet]\n    public IActionResult List() => Ok();\n\n    private void DeadHelper() {}\n}\n",
    )
    .unwrap();
    std::fs::write(
        api_dir.join("OrderPaidHandler.cs"),
        "public class OrderPaidEvent : INotification {}\npublic class OrderPaidHandler : INotificationHandler<OrderPaidEvent>\n{\n    public Task Handle(OrderPaidEvent e, CancellationToken ct) => Task.CompletedTask;\n}\n",
    )
    .unwrap();

    let mut config = Config::default();
    config.project.source_roots = vec!["src".into()];

    let calls = CallAnalysis {
        status: "ready".into(),
        analyzers: vec![CallAnalyzer {
            language: "csharp".into(),
            backend: "roslyn".into(),
            status: "ready".into(),
            files: 2,
            version: None,
            project: None,
            diagnostics: vec![],
        }],
        files: 2,
        classes: vec![
            CallClass {
                language: Some("csharp".into()),
                id: "csharp:Api/OrdersController.cs::OrdersController".into(),
                name: "OrdersController".into(),
                package: "Api".into(),
                file: "Api/OrdersController.cs".into(),
                graph_node: "Api/OrdersController.cs".into(),
                line: 3,
                kind: "class".into(),
                is_abstract: Some(false),
                visibility: Some("internal".into()),
                supertypes: vec![],
                supertype_sites: None,
                declaration_files: None,
            },
            CallClass {
                language: Some("csharp".into()),
                id: "csharp:Api/OrderPaidHandler.cs::OrderPaidHandler".into(),
                name: "OrderPaidHandler".into(),
                package: "Api".into(),
                file: "Api/OrderPaidHandler.cs".into(),
                graph_node: "Api/OrderPaidHandler.cs".into(),
                line: 2,
                kind: "class".into(),
                is_abstract: Some(false),
                visibility: Some("internal".into()),
                supertypes: vec![],
                supertype_sites: None,
                declaration_files: None,
            },
        ],
        methods: vec![
            CallMethod {
                id: "csharp:OrdersController#List()".into(),
                class_id: "csharp:Api/OrdersController.cs::OrdersController".into(),
                name: "List".into(),
                signature: "List()".into(),
                file: "Api/OrdersController.cs".into(),
                line: 6,
                end_line: Some(6),
                is_static: false,
                complexity: None,
            },
            CallMethod {
                id: "csharp:OrdersController#DeadHelper()".into(),
                class_id: "csharp:Api/OrdersController.cs::OrdersController".into(),
                name: "DeadHelper".into(),
                signature: "DeadHelper()".into(),
                file: "Api/OrdersController.cs".into(),
                line: 8,
                end_line: Some(8),
                is_static: false,
                complexity: None,
            },
            CallMethod {
                id: "csharp:OrderPaidHandler#Handle()".into(),
                class_id: "csharp:Api/OrderPaidHandler.cs::OrderPaidHandler".into(),
                name: "Handle".into(),
                signature: "Handle()".into(),
                file: "Api/OrderPaidHandler.cs".into(),
                line: 4,
                end_line: Some(4),
                is_static: false,
                complexity: None,
            },
        ],
        calls: vec![],
        ..Default::default()
    };

    let report = analyze_dead_code_with_calls(dir.path(), &config, &calls).expect("report");
    let internal_ids: Vec<&str> = report
        .internal_unreferenced
        .iter()
        .map(|s| s.symbol_id.as_str())
        .collect();

    assert!(
        !internal_ids.contains(&"csharp:OrdersController#List()"),
        "HTTP route handler must be excluded: {internal_ids:?}"
    );
    assert!(
        !internal_ids.contains(&"csharp:Api/OrdersController.cs::OrdersController"),
        "HTTP controller class must be excluded: {internal_ids:?}"
    );
    assert!(
        !internal_ids.contains(&"csharp:Api/OrderPaidHandler.cs::OrderPaidHandler"),
        "Domain event handler class must be excluded: {internal_ids:?}"
    );
    assert!(
        !internal_ids.contains(&"csharp:OrderPaidHandler#Handle()"),
        "Domain event handler method must be excluded: {internal_ids:?}"
    );
    assert!(
        internal_ids.contains(&"csharp:OrdersController#DeadHelper()"),
        "Dead private helper inside controller must still be flagged: {internal_ids:?}"
    );
}

#[test]
fn invalid_entry_point_glob_returns_config_error() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = Config::default();
    config.review.entry_points = vec!["[broken".into()];

    let err =
        analyze_dead_code_with_calls(dir.path(), &config, &CallAnalysis::default()).unwrap_err();
    assert!(matches!(err, ArchguardError::Config(_)), "{err:?}");
}
