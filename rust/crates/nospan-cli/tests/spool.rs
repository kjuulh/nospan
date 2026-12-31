//! Spool directory walking and the `failed/` move.

mod support;

use std::fs;

use nospan_cli::spool::{self, Signal, SpoolFile};
use support::{put, temp_dir};

fn names(files: &[SpoolFile]) -> Vec<String> {
    files
        .iter()
        .map(|f| {
            let name = f.path.file_name().expect("name").to_string_lossy();
            format!("{}/{name}", f.signal.as_str())
        })
        .collect()
}

#[test]
fn lists_finished_pb_files_per_signal_oldest_first() {
    let dir = temp_dir("spool-list");
    put(&dir, "logs", "200-1-b.pb", b"l");
    put(&dir, "traces", "300-1-c.pb", b"t");
    put(&dir, "traces", "100-1-a.pb", b"t");
    put(&dir, "traces", "150-1-x.pb.tmp", b"partial");
    put(&dir, "traces", "notes.txt", b"other");
    put(&dir, "metrics", "400-1-d.pb", b"m");
    put(&dir, "failed/traces", "50-1-z.pb", b"old");
    put(&dir, "unknown", "10-1-q.pb", b"?");
    fs::create_dir_all(dir.join("traces/dir.pb")).expect("dir");
    let files = spool::list(&dir).expect("list");
    assert_eq!(
        names(&files),
        [
            "traces/100-1-a.pb",
            "traces/300-1-c.pb",
            "logs/200-1-b.pb",
            "metrics/400-1-d.pb"
        ]
    );
}

#[cfg(unix)]
#[test]
fn skips_symlinks() {
    let dir = temp_dir("spool-symlink");
    let outside = put(&dir, "elsewhere", "secret.pb", b"x");
    fs::create_dir_all(dir.join("traces")).expect("dir");
    std::os::unix::fs::symlink(outside, dir.join("traces/1-1-a.pb")).expect("symlink");
    assert!(spool::list(&dir).expect("list").is_empty());
}

#[test]
fn missing_directories_are_empty() {
    let dir = temp_dir("spool-empty");
    assert!(spool::list(&dir).expect("list").is_empty());
    assert!(spool::list(&dir.join("nope")).expect("list").is_empty());
}

#[test]
fn moves_rejected_files_under_failed_by_signal() {
    let dir = temp_dir("spool-failed");
    let path = put(&dir, "logs", "1-1-a.pb", b"body");
    let file = SpoolFile {
        signal: Signal::Logs,
        path: path.clone(),
    };
    let target = spool::move_to_failed(&dir, &file).expect("move");
    assert_eq!(target, dir.join("failed/logs/1-1-a.pb"));
    assert!(!path.exists());
    assert_eq!(fs::read(target).expect("read"), b"body");
    assert!(spool::list(&dir).expect("list").is_empty());
}
