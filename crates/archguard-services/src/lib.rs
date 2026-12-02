//! `archguard-services` — L2: static service topology, datastores, SQL/DDL
//! table schemas and access readers, Kubernetes/Helm/Terraform deployments,
//! trace correlation, and GraphQL contracts (ADR 0026).

mod graphql;
mod graphql_changes;
pub mod graphql_contracts;
pub mod graphql_model;
mod graphql_scan;
#[cfg(test)]
mod manifest_render_tests;
mod service_flows;
mod service_projects;
pub mod services;
#[cfg(test)]
#[path = "../../archguard-engine/tests/support/test_clock.rs"]
mod test_clock;
pub mod yaml_guarded;

pub use graphql_contracts::save_graphql_baseline;
pub use graphql_model::{
    GraphqlArgument, GraphqlChange, GraphqlContract, GraphqlField, GraphqlLink, GraphqlReport,
    GraphqlType, GraphqlUnresolved,
};
pub use services::{analyze_service_set, analyze_services};
