//! A scratch spool directory and readers for what was written to it.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
};

use opentelemetry_proto::tonic::{
    collector::trace::v1::ExportTraceServiceRequest, trace::v1::Span,
};
use prost::Message;

static NEXT: AtomicU32 = AtomicU32::new(0);

/// A fresh, not yet created directory under the system temp dir.
pub fn scratch() -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("nospan-it-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

/// The `.pb` files in `<spool>/<signal>`, sorted by name.
pub fn files(spool: &Path, signal: &str) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(spool.join(signal)) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "pb"))
        .collect();
    files.sort();
    files
}

/// Every span in the spooled trace requests.
pub fn spans(spool: &Path) -> Vec<Span> {
    files(spool, "traces")
        .iter()
        .map(|path| ExportTraceServiceRequest::decode(fs::read(path).unwrap().as_slice()).unwrap())
        .flat_map(|r| r.resource_spans)
        .flat_map(|rs| rs.scope_spans)
        .flat_map(|ss| ss.spans)
        .collect()
}
