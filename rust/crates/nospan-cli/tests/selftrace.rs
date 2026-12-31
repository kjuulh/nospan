//! The CLI instruments itself with nospan: one span per run when a
//! destination is set, joined to the incoming TRACEPARENT.

mod support;

use std::{thread, time::Duration};

use support::{nospan, stub::Stub};

#[test]
fn exports_its_own_span_when_configured() {
    let stub = Stub::start(&[200]);
    let env = [
        ("OTEL_EXPORTER_OTLP_ENDPOINT", stub.url.as_str()),
        (
            "TRACEPARENT",
            "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01",
        ),
    ];
    let out = nospan(&["traceparent"], &env);
    assert!(out.status.success());
    for _ in 0..50 {
        if !stub.requests().is_empty() {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let requests = stub.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].path, "/v1/traces");
    let trace_id = [0x0a, 0xf7, 0x65, 0x19, 0x16, 0xcd, 0x43, 0xdd];
    let body = &requests[0].body;
    assert!(
        body.windows(8).any(|w| w == trace_id),
        "span joins the parent trace"
    );
}
