//! A fake OTLP/gRPC trace collector over plain HTTP/2 (h2c), built on h2.

use std::{
    net::TcpListener,
    sync::{Arc, Mutex},
};

use opentelemetry_http::{Bytes, Request, Response};
use opentelemetry_proto::tonic::collector::trace::v1::ExportTraceServiceRequest;
use prost::Message;

const TRACE_EXPORT: &str = "/opentelemetry.proto.collector.trace.v1.TraceService/Export";

type Store = Arc<Mutex<Vec<ExportTraceServiceRequest>>>;

pub struct GrpcCollector {
    pub endpoint: String,
    requests: Store,
}

impl GrpcCollector {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let requests = Store::default();
        let store = requests.clone();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(accept(listener, store));
        });
        Self { endpoint, requests }
    }

    pub fn requests(&self) -> Vec<ExportTraceServiceRequest> {
        self.requests.lock().unwrap().clone()
    }
}

async fn accept(listener: TcpListener, store: Store) {
    let listener = tokio::net::TcpListener::from_std(listener).unwrap();
    while let Ok((socket, _)) = listener.accept().await {
        let store = store.clone();
        tokio::spawn(async move {
            let Ok(mut conn) = h2::server::handshake(socket).await else {
                return;
            };
            while let Some(Ok((request, respond))) = conn.accept().await {
                tokio::spawn(answer(request, respond, store.clone()));
            }
        });
    }
}

/// Stores a trace export and answers OK with an empty response message.
async fn answer(
    request: Request<h2::RecvStream>,
    mut respond: h2::server::SendResponse<Bytes>,
    store: Store,
) {
    let path = request.uri().path().to_owned();
    let mut body = request.into_body();
    let mut bytes = Vec::new();
    while let Some(Ok(chunk)) = body.data().await {
        let _ = body.flow_control().release_capacity(chunk.len());
        bytes.extend_from_slice(&chunk);
    }
    if path == TRACE_EXPORT && bytes.len() >= 5 {
        let message = ExportTraceServiceRequest::decode(&bytes[5..]).unwrap();
        store.lock().unwrap().push(message);
    }
    let head = Response::builder()
        .header("content-type", "application/grpc")
        .body(())
        .unwrap();
    let trailers = Response::builder()
        .header("grpc-status", "0")
        .body(())
        .unwrap();
    let mut send = respond.send_response(head, false).unwrap();
    let _ = send.send_data(Bytes::from_static(&[0, 0, 0, 0, 0]), false);
    let _ = send.send_trailers(trailers.into_parts().0.headers);
}
