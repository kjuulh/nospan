//! The connect budget bounds name resolution too, not just TCP connect.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use reqwest::dns::{Addrs, Name, Resolve, Resolving};

use super::super::network::{CONNECT_TIMEOUT, builder};

/// A resolver that never answers, like a DNS server off the network.
struct Hang;

impl Resolve for Hang {
    fn resolve(&self, _name: Name) -> Resolving {
        Box::pin(std::future::pending::<Result<Addrs, _>>())
    }
}

#[test]
fn a_hanging_resolver_costs_the_connect_budget() {
    let send = || {
        let client = builder(Duration::from_secs(10))
            .dns_resolver(Arc::new(Hang))
            .build()
            .unwrap();
        let started = Instant::now();
        let result = client
            .post("http://collector.invalid:4318/v1/traces")
            .send();
        (result.is_err(), started.elapsed())
    };
    let (failed, elapsed) = std::thread::spawn(send).join().unwrap();
    assert!(failed);
    assert!(elapsed >= CONNECT_TIMEOUT, "{elapsed:?}");
    assert!(elapsed < Duration::from_millis(500), "{elapsed:?}");
}
