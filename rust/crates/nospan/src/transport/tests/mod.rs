mod network;

use std::sync::Arc;

use opentelemetry_http::{Bytes, HttpClient, HttpError, Request};

use super::{
    BoxedReply, Transport,
    reply::{Reply, status},
    report::Report,
    spill::SpillClient,
    spool::SpoolClient,
};
use crate::{block::block_on, signal::Signal, spool::Spool};

/// A network that always answers `code`, or fails to connect when `None`.
#[derive(Debug)]
struct Fake(Option<u16>);

impl HttpClient for Fake {
    fn send_bytes<'a, 'b>(&'a self, _request: Request<Bytes>) -> BoxedReply<'b>
    where
        'a: 'b,
        Self: 'b,
    {
        let reply: Reply = match self.0 {
            Some(code) => status(code),
            None => Err(HttpError::from("connection refused")),
        };
        Box::pin(std::future::ready(reply))
    }
}

fn request() -> Request<Bytes> {
    Request::post("http://x/v1/traces")
        .body(Bytes::from_static(b"batch"))
        .unwrap()
}

const REPORT: Report = Report {
    signal: Signal::Traces,
    debug: true,
};

fn spill(network: Option<u16>, spool: &Arc<Spool>) -> u16 {
    send(network, Some(SpoolClient::new(spool.clone(), REPORT)))
}

fn send(network: Option<u16>, spool: Option<SpoolClient>) -> u16 {
    let client = SpillClient::new(Box::new(Fake(network)), spool, REPORT);
    let reply = block_on(Transport::Spill(client).send_bytes(request()));
    reply.map_or(0, |r| r.status().as_u16())
}

fn spool(max_files: u64) -> (Arc<Spool>, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("nospan-tx-{}", crate::spool::unique_name()));
    (
        Arc::new(Spool::with_caps(dir.clone(), 1024, max_files)),
        dir,
    )
}

#[test]
fn failures_spill_and_report_delivered() {
    let (spool, dir) = spool(100);
    assert_eq!(spill(None, &spool), 200);
    assert_eq!(spill(Some(503), &spool), 200);
    assert_eq!(spill(Some(429), &spool), 200);
    assert_eq!(spool.dropped(), 0);
    assert_eq!(std::fs::read_dir(dir.join("traces")).unwrap().count(), 3);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn success_and_rejection_pass_through_untouched() {
    let (spool, dir) = spool(100);
    assert_eq!(spill(Some(204), &spool), 204);
    assert_eq!(spill(Some(400), &spool), 400);
    assert!(!dir.exists());
}

#[test]
fn full_spool_returns_the_original_failure() {
    let (spool, _dir) = spool(0);
    assert_eq!(spill(Some(502), &spool), 502);
    assert_eq!(spill(None, &spool), 0);
    assert_eq!(spool.dropped(), 2);
    let only = Transport::Spool(SpoolClient::new(spool.clone(), REPORT));
    let reply = block_on(only.send_bytes(request())).unwrap();
    assert_eq!(reply.status().as_u16(), 507);
}

#[test]
fn without_a_spool_failures_pass_through() {
    assert_eq!(send(Some(503), None), 503);
    assert_eq!(send(None, None), 0);
    assert_eq!(send(Some(200), None), 200);
}
