//! Unit tests for Services tab Service Coupling & Self-Calls view model.

use archguard_engine::core::{
    ServiceCouplingMetrics, ServiceCouplingReport, ServiceDependencyKind, ServiceEvidence,
    ServicePairCoupling, ServiceSelfCall, SharedTypeRef,
};
use slint::Model;

use super::coupling::Coupling;

fn sample_coupling_report() -> ServiceCouplingReport {
    ServiceCouplingReport {
        schema_version: 1,
        pairs: vec![ServicePairCoupling {
            from_service: "orders".into(),
            to_service: "billing".into(),
            call_count: 3,
            shared_types: vec![
                SharedTypeRef {
                    type_name: "InvoiceDto".into(),
                    file: "services/orders/client.ts".into(),
                    line: 12,
                    source_service: "orders".into(),
                    target_service: "billing".into(),
                },
                SharedTypeRef {
                    type_name: "Money".into(),
                    file: "services/orders/types.ts".into(),
                    line: 4,
                    source_service: "orders".into(),
                    target_service: "billing".into(),
                },
            ],
            shared_tables: vec!["invoices".into()],
        }],
        metrics: vec![ServiceCouplingMetrics {
            service: "orders".into(),
            fan_in: 1,
            fan_out: 2,
            instability: 2.0 / 3.0,
            shared_type_count: 2,
            self_call_count: 1,
        }],
        self_calls: vec![ServiceSelfCall {
            service: "orders".into(),
            kind: ServiceDependencyKind::HttpCall,
            evidence: vec![ServiceEvidence {
                file: "services/orders/self.ts".into(),
                pointer: "fetch".into(),
                line: Some(8),
                description: "HTTP call to orders".into(),
            }],
        }],
        attributed_shared_libraries: vec!["core-sdk".into()],
        limitations: vec![
            "Compiler/AST call analysis is unavailable; cross-service shared_types are unmeasured."
                .into(),
        ],
    }
}

#[test]
fn coupling_model_maps_self_calls_metrics_pairs_and_limitations() {
    let mut state = Coupling::new(sample_coupling_report());
    let m = state.model();
    assert_eq!(m.state, 1);
    assert_eq!(
        (m.self_call_count, m.pair_count, m.shared_type_total),
        (1, 1, 2)
    );
    assert_eq!(m.shared_libraries.as_str(), "core-sdk");
    assert!(m.has_unmeasured_types);
    assert_eq!(m.limitations.row_count(), 1);

    let sc = m.self_calls.row_data(0).expect("self call");
    assert_eq!(sc.service.as_str(), "orders");
    assert_eq!(
        sc.kind, 2,
        "HttpCall maps to ServicesData.kind-label index 2"
    );
    assert_eq!(sc.count, 1);
    let site = sc.sites.row_data(0).expect("self call site");
    assert_eq!(site.file.as_str(), "services/orders/self.ts");
    assert_eq!(site.line, 8);
    assert_eq!(site.location.as_str(), "services/orders/self.ts:8");

    let metric = m.metrics.row_data(0).expect("metric");
    assert_eq!(metric.service.as_str(), "orders");
    assert_eq!((metric.fan_in, metric.fan_out), (1, 2));
    assert_eq!(metric.instability.as_str(), "0.67");
    assert_eq!((metric.shared_types, metric.self_calls), (2, 1));

    let pair_closed = m.pairs.row_data(0).expect("pair");
    assert!(!pair_closed.open);
    assert_eq!(pair_closed.shared_type_count, 2);
    assert_eq!(pair_closed.shared_tables.as_str(), "invoices");

    state.choose_pair(0);
    let pair_open = state.model().pairs.row_data(0).expect("open pair");
    assert!(pair_open.open);
    assert_eq!(pair_open.shared_types.row_count(), 2);
    let st = pair_open.shared_types.row_data(0).expect("shared type");
    assert_eq!(st.type_name.as_str(), "InvoiceDto");
    assert_eq!(st.file.as_str(), "services/orders/client.ts");
    assert_eq!(st.line, 12);
    assert_eq!(st.location.as_str(), "services/orders/client.ts:12");
}

#[test]
fn coupling_error_state_reports_message() {
    let state = Coupling::from_result(Err("invalid services mapping".into()));
    let m = state.model();
    assert_eq!(m.state, 2);
    assert_eq!(m.error.as_str(), "invalid services mapping");
}
