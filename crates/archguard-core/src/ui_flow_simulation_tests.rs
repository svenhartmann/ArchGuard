//! Role simulation shared by CLI and MCP.
use crate::ui_flow::*;
use crate::ui_flow_simulation::simulate_roles;

fn endpoint(path: &str, access: AccessState) -> EndpointAccess {
    EndpointAccess {
        method: "GET".into(),
        path: path.into(),
        access,
        application: None,
        file: "Api.java".into(),
        line: 1,
        source: "test".into(),
        handler: None,
        sends: vec![],
    }
}

#[test]
fn chosen_roles_resolve_with_implied_roles_and_outcome_per_endpoint() {
    let flow = UiFlow {
        roles: vec![RoleDef {
            name: "ADMIN".into(),
            kind: RoleKind::Role,
            includes: vec!["USER".into()],
            application: None,
            file: "Sec.java".into(),
            line: 1,
            source: "test".into(),
        }],
        endpoints: vec![
            endpoint(
                "/user",
                AccessState::Protected(Condition::Role("USER".into())),
            ),
            endpoint("/open", AccessState::Open),
        ],
        ..UiFlow::default()
    };
    let chosen = Assignment {
        authenticated: true,
        roles: ["ADMIN".to_string()].into_iter().collect(),
        ..Assignment::default()
    };
    let sim = simulate_roles(&flow, &chosen);
    assert_eq!(sim.implied_roles, vec!["USER".to_string()]);
    assert!(sim.resolved.roles.contains("USER"));
    assert_eq!(sim.outcomes, vec![Outcome::Allowed, Outcome::Allowed]);
    assert!(sim.reaches.is_empty());
}

fn app_screen(id: &str, app: &str) -> Screen {
    Screen {
        id: id.into(),
        name: id.into(),
        kind: ScreenKind::Page,
        route: Some("/".into()),
        application: Some(app.into()),
        file: "A.tsx".into(),
        line: 1,
        access: AccessState::Protected(Condition::Policy("P".into())),
        weak: false,
        source: "test".into(),
    }
}

fn two_applications_one_convention() -> (UiFlow, Assignment) {
    let flow = UiFlow {
        screens: vec![app_screen("a", "A"), app_screen("b", "B")],
        policies: vec![PolicyDef {
            application: None,
            name: "P".into(),
            requires: Condition::Role("ADMIN".into()),
            file: "Startup.cs".into(),
            line: 2,
            source: "test".into(),
        }],
        role_conventions: vec![RoleConvention {
            application: Some("A".into()),
            role_case: NameCase::Insensitive,
            ..RoleConvention::default()
        }],
        ..UiFlow::default()
    };
    let chosen = Assignment {
        authenticated: true,
        roles: ["admin".to_string()].into_iter().collect(),
        ..Assignment::default()
    };
    (flow, chosen)
}

/// Review r1: two applications, only A has its own convention. The
/// simulation resolves once; resolving twice turned `a` into `denied`.

/// Resolving an assignment that is already resolved changes nothing, also
/// when an application has its own convention.
#[test]
fn resolving_a_resolved_assignment_changes_nothing() {
    let (flow, chosen) = two_applications_one_convention();
    let once = resolve_assignment(&flow, &chosen);
    assert_eq!(resolve_assignment(&flow, &once), once);
    // `screen_reaches` resolves itself and takes the resolved one as well
    let reaches = screen_reaches(&flow, &once);
    assert_eq!(reaches["a"], ScreenReach::Sure);
    assert_eq!(reaches["b"], ScreenReach::Denied);
}
