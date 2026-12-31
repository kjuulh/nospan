//! `nospan ship` against a local HTTP stub.

mod support;

use nospan_cli::ship::{Report, ShipError, ship};
use support::{env_of, nospan, put, stub::Stub, temp_dir};

#[test]
fn delivers_and_deletes_with_headers() {
    let dir = temp_dir("ship-ok");
    let trace = put(&dir, "traces", "1-1-a.pb", b"\x0a\x01t");
    let log = put(&dir, "logs", "2-1-b.pb", b"log");
    put(&dir, "traces", "3-1-c.pb.tmp", b"partial");
    let stub = Stub::start(&[200]);
    let env = env_of(&[(
        "OTEL_EXPORTER_OTLP_HEADERS",
        "authorization=Bearer%20s3cret",
    )]);
    let report = ship(&dir, Some(&stub.url), &env).expect("ship");
    assert_eq!((report.shipped, report.kept, report.failed), (2, 0, 0));
    assert!(!trace.exists() && !log.exists());
    assert!(dir.join("traces/3-1-c.pb.tmp").exists());
    let requests = stub.requests();
    let paths: Vec<&str> = requests.iter().map(|r| r.path.as_str()).collect();
    assert_eq!(paths, ["/v1/traces", "/v1/logs"]);
    assert_eq!(requests[0].body, b"\x0a\x01t");
    assert_eq!(
        requests[0].header("content-type"),
        Some("application/x-protobuf")
    );
    assert_eq!(requests[1].header("authorization"), Some("Bearer s3cret"));
}

#[test]
fn rejected_files_move_to_failed_and_shipping_continues() {
    let dir = temp_dir("ship-reject");
    put(&dir, "traces", "1-1-a.pb", b"bad");
    let good = put(&dir, "traces", "2-1-b.pb", b"good");
    let stub = Stub::start(&[400, 200]);
    let report = ship(&dir, Some(&stub.url), &env_of(&[])).expect("ship");
    assert_eq!((report.shipped, report.kept, report.failed), (1, 0, 1));
    assert!(!report.is_complete());
    assert!(dir.join("failed/traces/1-1-a.pb").exists());
    assert!(!good.exists());
}

#[test]
fn retryable_status_keeps_the_rest_and_stops() {
    for status in [429, 503] {
        let dir = temp_dir(&format!("ship-retry-{status}"));
        let a = put(&dir, "traces", "1-1-a.pb", b"a");
        let b = put(&dir, "metrics", "2-1-b.pb", b"b");
        let stub = Stub::start(&[status]);
        let report = ship(&dir, Some(&stub.url), &env_of(&[])).expect("ship");
        let expected = Report {
            kept: 2,
            stopped: Some(format!("HTTP {status}")),
            ..Report::default()
        };
        assert_eq!(report, expected);
        assert!(a.exists() && b.exists());
        assert_eq!(stub.requests().len(), 1);
    }
}

#[test]
fn network_error_keeps_files() {
    let dir = temp_dir("ship-network");
    let a = put(&dir, "logs", "1-1-a.pb", b"a");
    let closed = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", closed.local_addr().expect("addr"));
    drop(closed);
    let report = ship(&dir, Some(&url), &env_of(&[])).expect("ship");
    assert_eq!(report.kept, 1);
    assert!(report.stopped.is_some());
    assert!(a.exists());
}

#[test]
fn missing_endpoint_is_an_error_only_with_files() {
    let dir = temp_dir("ship-no-endpoint");
    assert_eq!(
        ship(&dir, None, &env_of(&[])).expect("empty"),
        Report::default()
    );
    put(&dir, "metrics", "1-1-a.pb", b"m");
    let err = ship(&dir, None, &env_of(&[])).expect_err("no endpoint");
    assert!(matches!(err, ShipError::NoEndpoint(_)));
}

#[test]
fn binary_uses_env_endpoint_and_exit_codes() {
    let dir = temp_dir("ship-bin");
    put(&dir, "traces", "1-1-a.pb", b"a");
    let path = dir.to_str().expect("utf8");
    let out = nospan(&["ship", path], &[]);
    assert_eq!(out.status.code(), Some(2));

    let stub = Stub::start(&[503, 200]);
    let env = [("OTEL_EXPORTER_OTLP_TRACES_ENDPOINT", stub.url.as_str())];
    assert_eq!(nospan(&["ship", path], &env).status.code(), Some(1));
    let out = nospan(&["ship", path], &env);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(stub.requests()[1].path, "/");
}

#[test]
fn config_errors_exit_2_and_runtime_errors_exit_1() {
    assert_eq!(
        ShipError::NoEndpoint(nospan_cli::spool::Signal::Logs).exit_code(),
        2
    );
    assert_eq!(ShipError::Usage("x").exit_code(), 2);
    assert_eq!(ShipError::Io(std::io::Error::other("disk")).exit_code(), 1);
}
