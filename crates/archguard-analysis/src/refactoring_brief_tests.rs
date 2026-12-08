//! Unit tests for executable refactoring briefs and renumbering-proof verification.

use archguard_core::{
    Cut, DependencyRule, Edge, Graph, LayerConfig, LayerOrigin, Node, NodeId, NodeKind, Ref,
};

use crate::refactoring_brief::{
    BRIEF_SCHEMA_VERSION, BriefMeta, BriefSource, MAX_BRIEF_EVIDENCE, build_refactoring_brief,
};
use crate::refactoring_brief_verify::{BriefCheckStatus, verify_refactoring_brief};
use crate::repair_plans::{DEFAULT_MAX_EXAMINED, plan_cycle_repairs};
use crate::simulate::{SimOp, apply_ops};

fn build(nodes: &[(&str, NodeKind, Option<&str>)], edges: &[(&str, &str)]) -> Graph {
    let id_of = |name: &str| -> NodeId {
        NodeId(
            nodes
                .iter()
                .position(|(n, _, _)| *n == name)
                .expect("endpoint must exist") as u32,
        )
    };
    Graph {
        schema_version: 1,
        root: "/repo".into(),
        semantic: None,
        review_kpis: None,
        nodes: nodes
            .iter()
            .enumerate()
            .map(|(i, (name, kind, parent))| Node {
                id: NodeId(i as u32),
                name: (*name).into(),
                kind: *kind,
                parent: parent.map(id_of),
                lang: None,
            })
            .collect(),
        edges: edges
            .iter()
            .enumerate()
            .map(|(idx, (from, to))| Edge {
                from: id_of(from),
                to: id_of(to),
                refs: vec![Ref {
                    file: (*from).into(),
                    line: (idx + 1) as u32,
                    raw: format!("import {to}"),
                }],
                count: Some(1),
            })
            .collect(),
    }
}

fn cycle_graph() -> Graph {
    build(
        &[
            ("app", NodeKind::Module, None),
            ("app/one.ts", NodeKind::File, Some("app")),
            ("lib", NodeKind::Module, None),
            ("lib/two.ts", NodeKind::File, Some("lib")),
        ],
        &[("app/one.ts", "lib/two.ts"), ("lib/two.ts", "app/one.ts")],
    )
}

fn declared_layers() -> Vec<LayerConfig> {
    vec![
        LayerConfig {
            name: "app".into(),
            contains: vec!["app".into(), "app/**".into()],
            may_depend_on: vec!["lib".into()],
            origin: LayerOrigin::Declared,
        },
        LayerConfig {
            name: "lib".into(),
            contains: vec!["lib".into(), "lib/**".into()],
            may_depend_on: vec![],
            origin: LayerOrigin::Declared,
        },
    ]
}

#[test]
fn cut_edge_brief_fails_before_fix_and_passes_after_fix() {
    let g = cycle_graph();
    let cut = Cut::at_depth(&g, 0);
    let ops = vec![SimOp::CutEdge {
        from: "lib".into(),
        to: "app".into(),
    }];
    let brief = build_refactoring_brief(
        &g,
        &cut,
        &ops,
        &declared_layers(),
        &[],
        BriefMeta {
            view_depth: 0,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(brief.schema_version, BRIEF_SCHEMA_VERSION);
    assert_eq!(brief.brief_id.len(), 16);
    assert_eq!(brief.operations.len(), 1);
    assert_eq!(brief.operations[0].reference_count, 1);
    assert_eq!(brief.operations[0].affected_files, vec!["lib/two.ts"]);
    assert_eq!(brief.target_invariants.resolved_cycles.len(), 1);
    assert_eq!(brief.target_invariants.removed_edges.len(), 1);

    // Before edit: fails with file:line evidence.
    let before = verify_refactoring_brief(&brief, &g, &cut, &declared_layers(), &[]).unwrap();
    assert_eq!(before.status, BriefCheckStatus::Fail);
    let edge_fail = before
        .checks
        .iter()
        .find(|c| c.check == "removed_edge" && c.status == BriefCheckStatus::Fail)
        .expect("removed_edge check fails");
    assert_eq!(edge_fail.evidence[0].file, "lib/two.ts");
    assert_eq!(edge_fail.evidence[0].line, 2);

    // After edit: passes.
    let fixed = apply_ops(&g, &ops).unwrap();
    let after = verify_refactoring_brief(
        &brief,
        &fixed,
        &Cut::at_depth(&fixed, 0),
        &declared_layers(),
        &[],
    )
    .unwrap();
    assert_eq!(after.status, BriefCheckStatus::Pass, "{after:?}");
}

#[test]
fn move_node_and_merge_briefs_verify_realization() {
    let g = build(
        &[
            ("app", NodeKind::Module, None),
            ("app/a", NodeKind::Module, Some("app")),
            ("app/a/a.ts", NodeKind::File, Some("app/a")),
            ("app/b", NodeKind::Module, Some("app")),
            ("app/b/b.ts", NodeKind::File, Some("app/b")),
            ("domain", NodeKind::Module, None),
            ("domain/x", NodeKind::Module, Some("domain")),
            ("domain/x/x.ts", NodeKind::File, Some("domain/x")),
        ],
        &[("app/a/a.ts", "domain/x/x.ts")],
    );
    let cut = Cut::at_depth(&g, 1);
    let move_ops = vec![SimOp::MoveNode {
        node: "domain/x".into(),
        new_parent: "app".into(),
    }];
    let move_brief =
        build_refactoring_brief(&g, &cut, &move_ops, &[], &[], BriefMeta::default()).unwrap();
    assert_eq!(move_brief.target_invariants.relocated_nodes.len(), 1);
    assert_eq!(
        verify_refactoring_brief(&move_brief, &g, &cut, &[], &[])
            .unwrap()
            .status,
        BriefCheckStatus::Fail
    );
    let moved = apply_ops(&g, &move_ops).unwrap();
    assert_eq!(
        verify_refactoring_brief(&move_brief, &moved, &Cut::at_depth(&moved, 1), &[], &[])
            .unwrap()
            .status,
        BriefCheckStatus::Pass
    );

    let merge_ops = vec![SimOp::Merge {
        survivor: "app/a".into(),
        absorbed: "app/b".into(),
    }];
    let merge_brief =
        build_refactoring_brief(&g, &cut, &merge_ops, &[], &[], BriefMeta::default()).unwrap();
    assert_eq!(merge_brief.target_invariants.merged_nodes.len(), 1);
    assert_eq!(
        verify_refactoring_brief(&merge_brief, &g, &cut, &[], &[])
            .unwrap()
            .status,
        BriefCheckStatus::Fail
    );
    let merged = apply_ops(&g, &merge_ops).unwrap();
    assert_eq!(
        verify_refactoring_brief(&merge_brief, &merged, &Cut::at_depth(&merged, 1), &[], &[])
            .unwrap()
            .status,
        BriefCheckStatus::Pass
    );
}

#[test]
fn repair_plan_brief_is_deterministic_and_verifies_after_applying_plan() {
    let g = cycle_graph();
    let plans =
        plan_cycle_repairs(&g, &["app".into(), "lib".into()], DEFAULT_MAX_EXAMINED).unwrap();
    let plan = &plans.plans[0];
    let meta = BriefMeta {
        source: BriefSource::RepairPlan,
        cycle_id: Some("scc-1".into()),
        view_depth: 0,
        ..Default::default()
    };
    let cut = Cut::at_depth(&g, 0);
    let b1 = build_refactoring_brief(&g, &cut, &plan.ops, &[], &[], meta.clone()).unwrap();
    let b2 = build_refactoring_brief(&g, &cut, &plan.ops, &[], &[], meta).unwrap();
    assert_eq!(b1, b2);
    assert_eq!(b1.created_from.source, BriefSource::RepairPlan);
    assert!(b1.created_from.cycle_hash.is_some());
    let fixed = apply_ops(&g, &plan.ops).unwrap();
    let res = verify_refactoring_brief(&b1, &fixed, &Cut::at_depth(&fixed, 0), &[], &[]).unwrap();
    assert_eq!(res.status, BriefCheckStatus::Pass);
}

#[test]
fn verification_survives_cycle_renumbering_and_catches_grown_cycle() {
    // Two disjoint cycles: {a, b} (scc-1) and {c, d} (scc-2).
    let g = build(
        &[
            ("a", NodeKind::File, None),
            ("b", NodeKind::File, None),
            ("c", NodeKind::File, None),
            ("d", NodeKind::File, None),
            ("e", NodeKind::File, None),
        ],
        &[("a", "b"), ("b", "a"), ("c", "d"), ("d", "c")],
    );
    let cut = Cut::at_depth(&g, 0);
    // Plan breaks scc-1 ({a, b}); scc-2 ({c, d}) will renumber to scc-1.
    let ops = vec![SimOp::CutEdge {
        from: "a".into(),
        to: "b".into(),
    }];
    let brief = build_refactoring_brief(
        &g,
        &cut,
        &ops,
        &[],
        &[],
        BriefMeta {
            view_depth: 0,
            ..Default::default()
        },
    )
    .unwrap();
    let fixed = apply_ops(&g, &ops).unwrap();
    let ok = verify_refactoring_brief(&brief, &fixed, &Cut::at_depth(&fixed, 0), &[], &[]).unwrap();
    assert_eq!(
        ok.status,
        BriefCheckStatus::Pass,
        "renumbered surviving scc-2 -> scc-1 must pass: {ok:?}"
    );

    // Grown cycle: instead of breaking {a, b}, edge a->b removed but a->e->b keeps {a, b, e} cyclic!
    let grown = build(
        &[
            ("a", NodeKind::File, None),
            ("b", NodeKind::File, None),
            ("c", NodeKind::File, None),
            ("d", NodeKind::File, None),
            ("e", NodeKind::File, None),
        ],
        &[("a", "e"), ("e", "b"), ("b", "a"), ("c", "d"), ("d", "c")],
    );
    let fail =
        verify_refactoring_brief(&brief, &grown, &Cut::at_depth(&grown, 0), &[], &[]).unwrap();
    assert_eq!(fail.status, BriefCheckStatus::Fail);
    assert!(
        fail.checks
            .iter()
            .any(|c| c.check == "resolved_cycle" && c.status == BriefCheckStatus::Fail),
        "grown cycle {{a,b,e}} must fail resolved_cycle: {fail:?}"
    );
}

#[test]
fn verification_rejects_new_layer_and_dependency_rule_violations() {
    let g = build(
        &[
            ("app", NodeKind::Module, None),
            ("app/a.ts", NodeKind::File, Some("app")),
            ("lib", NodeKind::Module, None),
            ("lib/b.ts", NodeKind::File, Some("lib")),
            ("util", NodeKind::Module, None),
            ("util/u.ts", NodeKind::File, Some("util")),
        ],
        &[
            ("app/a.ts", "util/u.ts"),
            ("util/u.ts", "app/a.ts"),
            ("app/a.ts", "lib/b.ts"),
        ],
    );
    let layers = declared_layers();
    let rules = vec![DependencyRule {
        name: "no-util-to-lib".into(),
        from: vec!["util/**".into()],
        to: vec!["lib/**".into()],
        ..Default::default()
    }];
    let cut = Cut::at_depth(&g, 0);
    let ops = vec![SimOp::CutEdge {
        from: "util".into(),
        to: "app".into(),
    }];
    let brief = build_refactoring_brief(
        &g,
        &cut,
        &ops,
        &layers,
        &rules,
        BriefMeta {
            view_depth: 0,
            ..Default::default()
        },
    )
    .unwrap();

    // Cut util -> app, but introduce forbidden lib -> app (layer) and util -> lib (rule).
    let broken = build(
        &[
            ("app", NodeKind::Module, None),
            ("app/a.ts", NodeKind::File, Some("app")),
            ("lib", NodeKind::Module, None),
            ("lib/b.ts", NodeKind::File, Some("lib")),
            ("util", NodeKind::Module, None),
            ("util/u.ts", NodeKind::File, Some("util")),
        ],
        &[
            ("app/a.ts", "util/u.ts"),
            ("lib/b.ts", "app/a.ts"),
            ("util/u.ts", "lib/b.ts"),
        ],
    );
    let res =
        verify_refactoring_brief(&brief, &broken, &Cut::at_depth(&broken, 0), &layers, &rules)
            .unwrap();
    assert_eq!(res.status, BriefCheckStatus::Fail);
    assert!(
        res.checks
            .iter()
            .any(|c| c.check == "no_new_layer_violations" && c.status == BriefCheckStatus::Fail)
    );
    assert!(
        res.checks.iter().any(
            |c| c.check == "no_new_dependency_violations" && c.status == BriefCheckStatus::Fail
        )
    );
}

#[test]
fn empty_ops_unknown_schema_and_evidence_cap_are_enforced() {
    let mut g = cycle_graph();
    let cut = Cut::at_depth(&g, 0);
    assert!(build_refactoring_brief(&g, &cut, &[], &[], &[], BriefMeta::default()).is_err());

    g.edges[1].refs = (1..=65)
        .map(|line| Ref {
            file: "lib/two.ts".into(),
            line,
            raw: format!("import {{ x{line} }} from '../app/one';"),
        })
        .collect();
    g.edges[1].count = Some(65);
    let ops = vec![SimOp::CutEdge {
        from: "lib".into(),
        to: "app".into(),
    }];
    let mut brief = build_refactoring_brief(
        &g,
        &cut,
        &ops,
        &[],
        &[],
        BriefMeta {
            view_depth: 0,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(brief.operations[0].evidence.len(), MAX_BRIEF_EVIDENCE);
    assert!(brief.operations[0].evidence_truncated);
    assert_eq!(brief.operations[0].reference_count, 65);

    brief.schema_version = 99;
    let err = verify_refactoring_brief(&brief, &g, &cut, &[], &[]).unwrap_err();
    assert!(err.to_string().contains("schema_version"));
}
