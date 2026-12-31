//! A fake OTLP/HTTP collector that keeps every trace export it receives.
#![allow(dead_code)]

use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
};

use opentelemetry_proto::tonic::{
    collector::trace::v1::ExportTraceServiceRequest,
    common::v1::{AnyValue, KeyValue, any_value::Value},
    trace::v1::Span,
};
use prost::Message;

pub const PARENT: &str = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";

pub struct Collector {
    url: String,
    requests: Arc<Mutex<Vec<ExportTraceServiceRequest>>>,
}

impl Collector {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let store = requests.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                serve(stream, &store);
            }
        });
        Self { url, requests }
    }

    /// An environment pointing at this collector, plus `extra`.
    pub fn env(&self, extra: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
        let mut vars: HashMap<String, String> = extra
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        vars.insert("OTEL_EXPORTER_OTLP_ENDPOINT".into(), self.url.clone());
        move |key| vars.get(key).cloned()
    }

    pub fn spans(&self) -> Vec<Span> {
        let requests = self.requests.lock().unwrap();
        requests
            .iter()
            .flat_map(|r| &r.resource_spans)
            .flat_map(|rs| &rs.scope_spans)
            .flat_map(|ss| ss.spans.clone())
            .collect()
    }

    pub fn resource_attr(&self, key: &str) -> Option<String> {
        let requests = self.requests.lock().unwrap();
        let resource = requests.first()?.resource_spans.first()?.resource.clone()?;
        string(&resource.attributes, key)
    }
}

fn serve(stream: TcpStream, store: &Mutex<Vec<ExportTraceServiceRequest>>) {
    let mut reader = BufReader::new(stream);
    let mut length = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    store
        .lock()
        .unwrap()
        .push(ExportTraceServiceRequest::decode(body.as_slice()).unwrap());
    let reply = "HTTP/1.1 200 OK\r\ncontent-type: application/x-protobuf\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
    let _ = reader.get_mut().write_all(reply.as_bytes());
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn value<'a>(attrs: &'a [KeyValue], key: &str) -> Option<&'a Value> {
    attrs
        .iter()
        .find(|kv| kv.key == key)?
        .value
        .as_ref()?
        .value
        .as_ref()
}

pub fn string(attrs: &[KeyValue], key: &str) -> Option<String> {
    match value(attrs, key)? {
        Value::StringValue(s) => Some(s.clone()),
        _ => None,
    }
}

pub fn int(attrs: &[KeyValue], key: &str) -> Option<i64> {
    match value(attrs, key)? {
        Value::IntValue(i) => Some(*i),
        _ => None,
    }
}

pub fn strings(attrs: &[KeyValue], key: &str) -> Option<Vec<String>> {
    let Value::ArrayValue(array) = value(attrs, key)? else {
        return None;
    };
    let text = |v: &AnyValue| match &v.value {
        Some(Value::StringValue(s)) => Some(s.clone()),
        _ => None,
    };
    array.values.iter().map(text).collect()
}

/// Every string anywhere in the span's attributes, for leak checks.
pub fn all_text(span: &Span) -> String {
    format!("{} {:?}", span.name, span.attributes)
}
