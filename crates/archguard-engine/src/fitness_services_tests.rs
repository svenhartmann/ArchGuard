use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use archguard_analysis::NodeAttributes;
use archguard_core::{
    AccessMode, CustomRule, DataContract, DataContractFinding, DataContractObject, FindingKind,
    FitnessRuleKind, FitnessSeverity, Graph, Node, NodeId, NodeKind, RouteStep, ServiceEvidence,
    ServiceRoute, ServiceTable, ServiceTopology, SharedDatastore, SharedDatastoreScope,
    SharedTableWriters, StringOrList, TableAccess, TableRuleMode,
};

use crate::fitness_services::{
    ServiceEvalContext, evaluate_service_rules, evaluate_service_rules_with,
};

fn empty_attrs() -> NodeAttributes {
    NodeAttributes::default()
}

fn sample_shared_topology() -> ServiceTopology {
    let mut topo = ServiceTopology::default();
    topo.datastores.shared.push(SharedDatastore {
        datastore: "postgres".into(),
        scope: SharedDatastoreScope::Table,
        database: Some("shop".into()),
        services: vec!["billing".into(), "reporting".into()],
        tables: vec!["orders".into(), "audit_log".into()],
        disjoint_tables: false,
        writers: vec![SharedTableWriters {
            table: "orders".into(),
            services: vec!["billing".into(), "reporting".into()],
        }],
        contracts: vec![],
    });
    topo.datastores.accesses.push(TableAccess {
        service: "billing".into(),
        table: "orders".into(),
        schema: Some("public".into()),
        mode: AccessMode::Write,
        evidence: vec![ServiceEvidence {
            file: "services/billing/orders.ts".into(),
            pointer: String::new(),
            line: Some(12),
            description: "INSERT INTO orders".into(),
        }],
    });
    topo.datastores.accesses.push(TableAccess {
        service: "reporting".into(),
        table: "orders".into(),
        schema: Some("public".into()),
        mode: AccessMode::Write,
        evidence: vec![ServiceEvidence {
            file: "services/reporting/orders.ts".into(),
            pointer: String::new(),
            line: Some(8),
            description: "UPDATE orders".into(),
        }],
    });
    topo
}

#[test]
fn forbid_shared_table_handles_any_write_unless_and_odcs_contracts() {
    let attrs = empty_attrs();
    let paths = BTreeMap::new();
    let ctx = ServiceEvalContext {
        root: Path::new("."),
        attrs: &attrs,
        source_paths: &paths,
    };
    let base_topo = sample_shared_topology();

    // 1. Without ODCS, unless_contracted = true MUST STILL report both shared tables.
    let rule_any = CustomRule {
        id: "no-shared".into(),
        kind: Some(FitnessRuleKind::ForbidSharedTable),
        unless_contracted: Some(true),
        access_mode: Some(TableRuleMode::Any),
        ..CustomRule::default()
    };
    let findings = evaluate_service_rules_with(&ctx, std::slice::from_ref(&rule_any), || {
        Ok(base_topo.clone())
    })
    .unwrap();
    assert_eq!(findings.len(), 2, "{findings:?}");

    // 2. access_mode = "write" ignores read-only `audit_log` and reports only `orders`.
    let rule_write = CustomRule {
        id: "no-shared-write".into(),
        kind: Some(FitnessRuleKind::ForbidSharedTable),
        unless_contracted: Some(true),
        access_mode: Some(TableRuleMode::Write),
        ..CustomRule::default()
    };
    let write_findings =
        evaluate_service_rules_with(&ctx, std::slice::from_ref(&rule_write), || {
            Ok(base_topo.clone())
        })
        .unwrap();
    assert_eq!(write_findings.len(), 1, "{write_findings:?}");
    assert!(
        write_findings[0]
            .message
            .as_deref()
            .unwrap()
            .contains("orders")
    );

    // 3. unless: `table:audit_*` and `reporting -> table:orders` exempt both tables.
    let mut exempted_rule = rule_any.clone();
    exempted_rule.unless = Some(StringOrList::from(
        &["table:audit_*", "reporting -> table:orders"][..],
    ));
    let none =
        evaluate_service_rules_with(&ctx, &[exempted_rule], || Ok(base_topo.clone())).unwrap();
    assert!(none.is_empty(), "{none:?}");

    // 4. Active ODCS contract for (public, orders) exempts `orders` under `any` and `write`.
    let mut contracted_topo = base_topo.clone();
    contracted_topo.data_contracts.contracts.push(DataContract {
        id: "urn:datacontract:shop:orders".into(),
        name: "orders".into(),
        status: "active".into(),
        service: Some("billing".into()),
        objects: vec![DataContractObject {
            name: "orders".into(),
            physical_name: Some("orders".into()),
            schema: Some("public".into()),
            ..DataContractObject::default()
        }],
        ..DataContract::default()
    });
    let after_contract =
        evaluate_service_rules_with(&ctx, std::slice::from_ref(&rule_write), || {
            Ok(contracted_topo.clone())
        })
        .unwrap();
    assert!(
        after_contract.is_empty(),
        "active ODCS contract must exempt orders: {after_contract:?}"
    );

    // 5. Draft ODCS contract does NOT exempt.
    let mut draft_topo = contracted_topo.clone();
    draft_topo.data_contracts.contracts[0].status = "draft".into();
    let draft_res =
        evaluate_service_rules_with(&ctx, std::slice::from_ref(&rule_write), || Ok(draft_topo))
            .unwrap();
    assert_eq!(draft_res.len(), 1);

    // 6. Active ODCS contract with `contract_undeclared_writer` under `write` MUST NOT exempt.
    let mut undeclared_topo = contracted_topo;
    undeclared_topo
        .data_contracts
        .findings
        .push(DataContractFinding {
            kind: "contract_undeclared_writer".into(),
            contract_id: "urn:datacontract:shop:orders".into(),
            subject: "orders".into(),
            message: "reporting writes orders".into(),
            services: vec!["reporting".into()],
            evidence: vec![],
        });
    let undeclared_res =
        evaluate_service_rules_with(&ctx, &[rule_write], || Ok(undeclared_topo)).unwrap();
    assert_eq!(undeclared_res.len(), 1, "{undeclared_res:?}");
}

#[test]
fn forbid_shared_table_reads_real_odcs_contract_from_fixture_directory() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/fitness-functions/04/odcs-shop");
    let attrs = empty_attrs();
    let paths = BTreeMap::new();
    let ctx = ServiceEvalContext {
        root: &fixture,
        attrs: &attrs,
        source_paths: &paths,
    };

    // Without unless_contracted: real `orders` shared table is detected as a violation.
    let strict = CustomRule {
        id: "strict-no-shared".into(),
        kind: Some(FitnessRuleKind::ForbidSharedTable),
        unless_contracted: Some(false),
        ..CustomRule::default()
    };
    let strict_findings = evaluate_service_rules(&ctx, &[strict]).unwrap();
    assert_eq!(strict_findings.len(), 1, "{strict_findings:?}");

    // With unless_contracted = true: real `orders.odcs.yaml` active contract exempts it!
    let contracted = CustomRule {
        id: "contracted-no-shared".into(),
        kind: Some(FitnessRuleKind::ForbidSharedTable),
        unless_contracted: Some(true),
        ..CustomRule::default()
    };
    let contracted_findings = evaluate_service_rules(&ctx, &[contracted]).unwrap();
    assert!(
        contracted_findings.is_empty(),
        "real active ODCS contract should exempt shared table: {contracted_findings:?}"
    );
}

#[test]
fn forbid_direct_table_access_checks_evidence_lines_unless_and_ignores_lookalike_dir() {
    let graph = Graph {
        schema_version: 1,
        root: "/direct".into(),
        nodes: vec![
            Node {
                id: NodeId(0),
                name: "ui/orders_page.ts".into(),
                kind: NodeKind::File,
                parent: None,
                lang: Some("ts".into()),
            },
            Node {
                id: NodeId(1),
                name: "ui/admin/report.ts".into(),
                kind: NodeKind::File,
                parent: None,
                lang: Some("ts".into()),
            },
            Node {
                id: NodeId(2),
                name: "ui_extra/query.ts".into(),
                kind: NodeKind::File,
                parent: None,
                lang: Some("ts".into()),
            },
        ],
        edges: vec![],
        semantic: None,
        review_kpis: None,
    };
    let attrs = NodeAttributes::build(&graph, &[], None, None).unwrap();
    let paths = BTreeMap::from([
        ("ui/orders_page.ts".into(), "src/ui/orders_page.ts".into()),
        ("ui/admin/report.ts".into(), "src/ui/admin/report.ts".into()),
        ("ui_extra/query.ts".into(), "src/ui_extra/query.ts".into()),
    ]);
    let ctx = ServiceEvalContext {
        root: Path::new("."),
        attrs: &attrs,
        source_paths: &paths,
    };

    let mut topo = ServiceTopology::default();
    topo.datastores.accesses.push(TableAccess {
        service: "web".into(),
        table: "orders".into(),
        schema: None,
        mode: AccessMode::Read,
        evidence: vec![
            ServiceEvidence {
                file: "src/ui/orders_page.ts".into(),
                pointer: String::new(),
                line: Some(42),
                description: "SELECT * FROM orders".into(),
            },
            ServiceEvidence {
                file: "src/ui/admin/report.ts".into(),
                pointer: String::new(),
                line: Some(15),
                description: "SELECT * FROM orders".into(),
            },
            ServiceEvidence {
                file: "src/ui_extra/query.ts".into(),
                pointer: String::new(),
                line: Some(9),
                description: "SELECT * FROM orders".into(),
            },
        ],
    });
    topo.datastores.tables.push(ServiceTable {
        service: "web".into(),
        name: "sessions".into(),
        evidence: vec![ServiceEvidence {
            file: "src/ui/orders_page.ts".into(),
            pointer: String::new(),
            line: Some(77),
            description: "CREATE TABLE sessions".into(),
        }],
        ..ServiceTable::default()
    });

    let rule = CustomRule {
        id: "ui-no-sql".into(),
        kind: Some(FitnessRuleKind::ForbidDirectTableAccess),
        scope: Some(StringOrList::from(&["ui/**"][..])),
        unless: Some(StringOrList::from(&["ui/admin/**"][..])),
        access_mode: Some(TableRuleMode::Any),
        ..CustomRule::default()
    };

    let findings = evaluate_service_rules_with(&ctx, &[rule], || Ok(topo.clone())).unwrap();
    // ui/orders_page.ts hits `orders` (accesses, line 42) and `sessions` (tables, line 77).
    // ui/admin/report.ts is exempted by unless; ui_extra/query.ts is a lookalike (ignored).
    assert_eq!(findings.len(), 2, "{findings:?}");
    let lines: Vec<u32> = findings
        .iter()
        .flat_map(|f| f.evidence.iter().map(|e| e.line))
        .collect();
    assert!(lines.contains(&42), "{lines:?}");
    assert!(lines.contains(&77), "{lines:?}");
    assert!(findings.iter().all(|f| f.nodes == ["ui/orders_page.ts"]));
}

#[test]
fn forbid_sync_call_from_event_handler_allows_event_forwarding_and_honors_unless() {
    let attrs = empty_attrs();
    let paths = BTreeMap::new();
    let ctx = ServiceEvalContext {
        root: Path::new("."),
        attrs: &attrs,
        source_paths: &paths,
    };

    let mut topo = ServiceTopology::default();
    topo.routes.push(ServiceRoute {
        service: "billing".into(),
        method: "EVENT".into(),
        path: "order.created".into(),
        file: "services/billing/consumer.ts".into(),
        line: 10,
        steps: vec![
            RouteStep {
                to: "analytics".into(),
                method: "EVENT".into(),
                path: "invoice.issued".into(),
                line: 14,
                parallel: false,
            },
            RouteStep {
                to: "inventory".into(),
                method: "POST".into(),
                path: "/reserve".into(),
                line: 18,
                parallel: false,
            },
            RouteStep {
                to: "notifications".into(),
                method: "POST".into(),
                path: "/email".into(),
                line: 22,
                parallel: false,
            },
        ],
        failures: vec![],
        catches: false,
    });
    // Non-event HTTP route making sync call must be ignored.
    topo.routes.push(ServiceRoute {
        service: "api".into(),
        method: "POST".into(),
        path: "/checkout".into(),
        file: "services/api/checkout.ts".into(),
        line: 5,
        steps: vec![RouteStep {
            to: "inventory".into(),
            method: "POST".into(),
            path: "/reserve".into(),
            line: 9,
            parallel: false,
        }],
        failures: vec![],
        catches: false,
    });

    let rule = CustomRule {
        id: "no-sync-in-events".into(),
        kind: Some(FitnessRuleKind::ForbidSyncCallFromEventHandler),
        unless: Some(StringOrList::from(
            &["billing -> service:notifications"][..],
        )),
        severity: FitnessSeverity::Error,
        ..CustomRule::default()
    };

    let findings = evaluate_service_rules_with(&ctx, &[rule], || Ok(topo.clone())).unwrap();
    // EVENT->EVENT (analytics) allowed, billing->notifications exempted, only billing->inventory violates.
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].kind, FindingKind::FitnessRule);
    assert_eq!(findings[0].nodes, ["billing", "inventory"]);
    assert_eq!(findings[0].evidence[0].line, 18);
}

#[test]
fn service_topology_loader_is_strictly_lazy() {
    let attrs = empty_attrs();
    let paths = BTreeMap::new();
    let ctx = ServiceEvalContext {
        root: Path::new("."),
        attrs: &attrs,
        source_paths: &paths,
    };

    // Non-service rule must NOT invoke topology loader.
    let non_service = CustomRule {
        id: "metric-only".into(),
        kind: Some(FitnessRuleKind::Metric),
        ..CustomRule::default()
    };
    let mut calls = 0usize;
    let res = evaluate_service_rules_with(&ctx, &[non_service], || {
        calls += 1;
        Ok(ServiceTopology::default())
    })
    .unwrap();
    assert!(res.is_empty());
    assert_eq!(calls, 0);

    // Two service rules invoke topology loader at most ONCE.
    let two_service_rules = vec![
        CustomRule {
            id: "s1".into(),
            kind: Some(FitnessRuleKind::ForbidSharedTable),
            ..CustomRule::default()
        },
        CustomRule {
            id: "s2".into(),
            kind: Some(FitnessRuleKind::ForbidSyncCallFromEventHandler),
            ..CustomRule::default()
        },
    ];
    let _ = evaluate_service_rules_with(&ctx, &two_service_rules, || {
        calls += 1;
        Ok(ServiceTopology::default())
    })
    .unwrap();
    assert_eq!(calls, 1);
}

#[test]
fn forbid_direct_table_access_treats_bare_globs_strictly_as_paths_not_service_names() {
    let mut attrs = empty_attrs();
    attrs.nodes.insert(
        NodeId(1),
        archguard_analysis::NodeMeta {
            path: "repositories/order_repo.ts".into(),
            layer: None,
            owners: vec![],
            service: Some("controllers".into()),
        },
    );
    let mut paths = BTreeMap::new();
    paths.insert(
        "repositories/order_repo.ts".into(),
        "repositories/order_repo.ts".into(),
    );
    let ctx = ServiceEvalContext {
        root: Path::new("."),
        attrs: &attrs,
        source_paths: &paths,
    };

    let mut topo = ServiceTopology::default();
    topo.datastores.accesses.push(TableAccess {
        service: "controllers".into(),
        table: "orders".into(),
        schema: Some("public".into()),
        mode: AccessMode::Read,
        evidence: vec![ServiceEvidence {
            file: "repositories/order_repo.ts".into(),
            pointer: String::new(),
            line: Some(12),
            description: "SELECT * FROM orders".into(),
        }],
    });

    // Bare glob "controllers" is strictly a path selector (ADR 0032 §2): must NOT match
    // repositories/order_repo.ts just because its service is named "controllers".
    let bare_rule = CustomRule {
        id: "bare-path-only".into(),
        kind: Some(FitnessRuleKind::ForbidDirectTableAccess),
        scope: Some(StringOrList::from("controllers")),
        severity: FitnessSeverity::Error,
        ..CustomRule::default()
    };
    let bare_findings =
        evaluate_service_rules_with(&ctx, &[bare_rule], || Ok(topo.clone())).unwrap();
    assert!(
        bare_findings
            .iter()
            .all(|f| !f.id.starts_with("fitness:bare-path-only:")),
        "bare glob must not match service name: {bare_findings:?}"
    );

    // Explicit `service:controllers` DOES match.
    let svc_rule = CustomRule {
        id: "explicit-service".into(),
        kind: Some(FitnessRuleKind::ForbidDirectTableAccess),
        scope: Some(StringOrList::from("service:controllers")),
        severity: FitnessSeverity::Error,
        ..CustomRule::default()
    };
    let svc_findings = evaluate_service_rules_with(&ctx, &[svc_rule], || Ok(topo)).unwrap();
    assert_eq!(svc_findings.len(), 1, "{svc_findings:?}");
    assert!(svc_findings[0].id.starts_with("fitness:explicit-service:"));
}
