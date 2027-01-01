//! `https://` endpoints under every TLS feature set (`tls-aws-lc`,
//! `tls-ring`, `tls-no-provider`, none): nothing panics, and a batch that
//! can't be sent spills. With a bundled provider the client really starts
//! a TLS handshake.

mod support;

use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    sync::mpsc,
    thread,
};

use nospan::Config;
use support::spool::{files, scratch};

/// Exports one trace to `url` with a spool; returns the spooled files.
fn export(url: String) -> usize {
    let dir = scratch();
    let spool = dir.display().to_string();
    let env = move |key: &str| match key {
        "OTEL_EXPORTER_OTLP_ENDPOINT" => Some(url.clone()),
        "NOSPAN_SPOOL" => Some(spool.clone()),
        _ => None,
    };
    let tel = nospan::init_with_env(Config::new("demo", "1"), env);
    assert!(tel.is_enabled());
    let _ = tel.finish(0);
    let spooled = files(&dir, "traces").len();
    let _ = fs::remove_dir_all(dir);
    spooled
}

/// An `https://` URL whose server keeps the first byte it reads and
/// answers in plain HTTP, so any TLS handshake fails.
fn plain_server() -> (String, mpsc::Receiver<u8>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("https://{}", listener.local_addr().unwrap());
    let (seen, first) = mpsc::channel();
    thread::spawn(move || {
        let Ok((mut stream, _)) = listener.accept() else {
            return;
        };
        let mut byte = [0u8; 1];
        if stream.read_exact(&mut byte).is_ok() {
            let _ = seen.send(byte[0]);
        }
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n");
    });
    (url, first)
}

#[test]
fn https_to_a_refused_port_spills() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("https://{}", listener.local_addr().unwrap());
    drop(listener);
    assert_eq!(export(url), 1);
}

#[test]
fn failed_handshake_spills() {
    let (url, first) = plain_server();
    assert_eq!(export(url), 1);
    if cfg!(any(feature = "tls-ring", feature = "tls-aws-lc")) {
        // 0x16: a TLS handshake record, the ClientHello.
        assert_eq!(first.try_recv().ok(), Some(0x16));
    }
}

/// gRPC to an `https://` endpoint never panics: with no usable provider
/// (`tls-no-provider` alone, or no TLS feature) the signal is dropped.
#[cfg(feature = "grpc")]
#[test]
fn grpc_over_https_never_panics() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("https://{}", listener.local_addr().unwrap());
    drop(listener);
    let env = move |key: &str| match key {
        "OTEL_EXPORTER_OTLP_ENDPOINT" => Some(url.clone()),
        "OTEL_EXPORTER_OTLP_PROTOCOL" => Some("grpc".to_owned()),
        _ => None,
    };
    let tel = nospan::init_with_env(Config::new("demo", "1"), env);
    let _ = tel.finish(0);
}
