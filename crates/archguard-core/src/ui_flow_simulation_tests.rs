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
