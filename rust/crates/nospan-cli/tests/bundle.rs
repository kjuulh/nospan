//! `nospan bundle`: writes one record file atomically, optional removal.

mod support;

use std::fs;

use nospan_cli::{
    bundle::{Summary, bundle, format::Reader},
    spool::Signal,
};
use support::{nospan, put, temp_dir};

fn records(path: &std::path::Path) -> Vec<(Signal, Vec<u8>)> {
    let file = fs::File::open(path).expect("open bundle");
    let reader = Reader::new(std::io::BufReader::new(file)).expect("magic");
    reader
        .map(|r| r.expect("record"))
        .map(|r| (r.signal, r.body))
        .collect()
}

#[test]
fn bundles_finished_files_and_keeps_sources() {
    let dir = temp_dir("bundle-keep");
    let spool = dir.join("spool");
    let a = put(&spool, "traces", "1-1-a.pb", b"a");
    put(&spool, "logs", "2-1-b.pb", b"b");
    put(&spool, "traces", "3-1-c.pb.tmp", b"partial");
    put(&spool, "failed/traces", "0-1-z.pb", b"old");
    let out = dir.join("out.nospan");
    let summary = bundle(&spool, &out, false).expect("bundle");
    assert_eq!(
        summary,
        Summary {
            records: 2,
            removed: 0
        }
    );
    assert_eq!(
        records(&out),
        [
            (Signal::Traces, b"a".to_vec()),
            (Signal::Logs, b"b".to_vec())
        ]
    );
    assert!(a.exists());
    assert!(!dir.join("out.nospan.tmp").exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&out).expect("meta").permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[test]
fn remove_deletes_sources_after_the_bundle_exists() {
    let dir = temp_dir("bundle-remove");
    let spool = dir.join("spool");
    let a = put(&spool, "metrics", "1-1-a.pb", b"m");
    let out = dir.join("b.nospan");
    let summary = bundle(&spool, &out, true).expect("bundle");
    assert_eq!(summary.removed, 1);
    assert!(!a.exists());
    assert_eq!(records(&out), [(Signal::Metrics, b"m".to_vec())]);
}

#[test]
fn failed_write_leaves_sources_and_no_bundle() {
    let dir = temp_dir("bundle-fail");
    let spool = dir.join("spool");
    let a = put(&spool, "traces", "1-1-a.pb", b"a");
    let out = dir.join("b.nospan");
    fs::write(dir.join("b.nospan.tmp"), b"someone else's").expect("tmp");
    assert!(bundle(&spool, &out, true).is_err());
    assert!(a.exists() && !out.exists());
    assert_eq!(
        fs::read(dir.join("b.nospan.tmp")).expect("tmp"),
        b"someone else's"
    );
    let missing = dir.join("nope/b.nospan");
    assert!(bundle(&spool, &missing, true).is_err());
    assert!(a.exists());
}

#[test]
fn binary_writes_bundle_and_requires_output() {
    let dir = temp_dir("bundle-bin");
    let spool = dir.join("spool");
    put(&spool, "logs", "1-1-a.pb", b"l");
    let spool = spool.to_str().expect("utf8");
    assert_eq!(nospan(&["bundle", spool], &[]).status.code(), Some(2));
    let out = dir.join("x.nospan");
    let run = nospan(&["bundle", spool, "-o", out.to_str().expect("utf8")], &[]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(records(&out), [(Signal::Logs, b"l".to_vec())]);
}
