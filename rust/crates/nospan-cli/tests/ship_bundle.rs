//! `nospan ship <bundle>` against a local HTTP stub.

mod support;

use std::{
    fs,
    path::{Path, PathBuf},
};

use nospan_cli::{
    bundle::{
        Reader,
        format::{MAGIC, write_magic, write_record},
    },
    ship::{Report, ShipError, ship_bundle},
    spool::Signal,
};
use support::{env_of, nospan, stub::Stub, temp_dir};

fn write_bundle(path: &Path, records: &[(Signal, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    write_magic(&mut out).expect("magic");
    for (signal, body) in records {
        write_record(&mut out, *signal, body).expect("record");
    }
    fs::write(path, &out).expect("write bundle");
    out
}

fn bodies(path: &Path) -> Vec<Vec<u8>> {
    let reader = Reader::new(fs::File::open(path).expect("open")).expect("magic");
    reader.map(|r| r.expect("record").body).collect()
}

fn sample(name: &str) -> (PathBuf, Vec<u8>) {
    let dir = temp_dir(name);
    let input = dir.join("in.nospan");
    let records: [(Signal, &[u8]); 3] = [
        (Signal::Traces, b"one"),
        (Signal::Logs, b"two"),
        (Signal::Metrics, b"three"),
    ];
    let bytes = write_bundle(&input, &records);
    (input, bytes)
}

#[test]
fn delivers_every_record_and_leaves_the_bundle_alone() {
    let (input, bytes) = sample("ship-bundle-ok");
    let stub = Stub::start(&[200]);
    let out = input.with_file_name("failed.nospan");
    let report = ship_bundle(&input, Some(&stub.url), &env_of(&[]), Some(&out)).expect("ship");
    assert_eq!((report.shipped, report.kept, report.failed), (3, 0, 0));
    let paths: Vec<String> = stub.requests().into_iter().map(|r| r.path).collect();
    assert_eq!(paths, ["/v1/traces", "/v1/logs", "/v1/metrics"]);
    assert_eq!(stub.requests()[2].body, b"three");
    assert_eq!(fs::read(&input).expect("read"), bytes);
    assert_eq!(fs::read(&out).expect("failed-out"), MAGIC);
}

#[test]
fn undelivered_records_go_to_failed_out() {
    let (input, _) = sample("ship-bundle-partial");
    let stub = Stub::start(&[400, 503]);
    let out = input.with_file_name("failed.nospan");
    let report = ship_bundle(&input, Some(&stub.url), &env_of(&[]), Some(&out)).expect("ship");
    let expected = Report {
        shipped: 0,
        kept: 2,
        failed: 1,
        stopped: Some("HTTP 503".to_owned()),
    };
    assert_eq!(report, expected);
    assert_eq!(stub.requests().len(), 2);
    assert_eq!(
        bodies(&out),
        [b"one".to_vec(), b"two".to_vec(), b"three".to_vec()]
    );
}

#[test]
fn malformed_bundle_sends_nothing() {
    let (input, bytes) = sample("ship-bundle-bad");
    fs::write(&input, &bytes[..bytes.len() - 1]).expect("truncate");
    let stub = Stub::start(&[200]);
    let err = ship_bundle(&input, Some(&stub.url), &env_of(&[]), None).expect_err("bad");
    assert!(matches!(err, ShipError::Format(_)), "{err}");
    assert!(stub.requests().is_empty());
    let out = nospan(
        &[
            "ship",
            input.to_str().expect("utf8"),
            "--endpoint",
            &stub.url,
        ],
        &[],
    );
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("truncated at byte"));
}

#[test]
fn failed_out_must_not_replace_the_input() {
    let (input, bytes) = sample("ship-bundle-same");
    let err = ship_bundle(&input, Some("http://x"), &env_of(&[]), Some(&input)).expect_err("same");
    assert!(matches!(err, ShipError::Usage(_)));
    assert_eq!(fs::read(&input).expect("read"), bytes);
}

#[test]
fn binary_exit_codes_for_bundles() {
    let (input, _) = sample("ship-bundle-bin");
    let input = input.to_str().expect("utf8");
    let stub = Stub::start(&[200, 404, 200]);
    let env = [("OTEL_EXPORTER_OTLP_ENDPOINT", stub.url.as_str())];
    let out = nospan(&["ship", input], &env);
    assert_eq!(out.status.code(), Some(1), "one record was rejected");
    let ok = Stub::start(&[200]);
    let out = nospan(&["ship", input, "--endpoint", &ok.url], &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let dir = temp_dir("ship-bundle-dir");
    let dir = dir.to_str().expect("utf8");
    let out = nospan(&["ship", dir, "--failed-out", "x"], &[]);
    assert_eq!(out.status.code(), Some(2));
}
