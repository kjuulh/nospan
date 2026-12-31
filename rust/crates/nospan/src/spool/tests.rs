use std::{fs, path::PathBuf};

use super::{Spool, name, usage};
use crate::signal::Signal;

fn scratch(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nospan-{test}-{}", name::unique()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn files(dir: &PathBuf) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

#[test]
fn writes_one_pb_file_per_batch_in_the_signal_dir() {
    let root = scratch("write");
    let spool = Spool::new(root.join("spool"));
    spool.write(Signal::Traces, b"one").unwrap();
    spool.write(Signal::Logs, b"two").unwrap();

    let traces = files(&root.join("spool/traces"));
    assert_eq!(traces.len(), 1);
    let parts: Vec<&str> = traces[0].trim_end_matches(".pb").split('-').collect();
    assert!(traces[0].ends_with(".pb"));
    assert_eq!(parts.len(), 3);
    assert!(parts[0].parse::<u128>().is_ok());
    assert_eq!(parts[1], std::process::id().to_string());
    assert_eq!(parts[2].len(), 16);
    let body = fs::read(root.join("spool/traces").join(&traces[0])).unwrap();
    assert_eq!(body, b"one");
    assert_eq!(files(&root.join("spool/logs")).len(), 1);
    assert_eq!(spool.dropped(), 0);
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn directories_are_0700_and_files_0600() {
    use std::os::unix::fs::PermissionsExt;
    let root = scratch("modes").join("spool");
    Spool::new(root.clone())
        .write(Signal::Metrics, b"m")
        .unwrap();
    let mode = |p: &PathBuf| fs::metadata(p).unwrap().permissions().mode() & 0o777;
    let dir = root.join("metrics");
    let file = dir.join(&files(&dir)[0]);
    assert_eq!(mode(&root), 0o700);
    assert_eq!(mode(&dir), 0o700);
    assert_eq!(mode(&file), 0o600);
    fs::remove_dir_all(root.parent().unwrap()).unwrap();
}

#[test]
fn full_spool_drops_and_counts() {
    let root = scratch("full");
    let by_count = Spool::with_caps(root.clone(), 1024, 2);
    by_count.write(Signal::Traces, b"a").unwrap();
    by_count.write(Signal::Logs, b"b").unwrap();
    assert!(by_count.write(Signal::Traces, b"c").is_err());
    assert_eq!(by_count.dropped(), 1);

    let by_size = Spool::with_caps(root.clone(), 4, 100);
    assert!(by_size.write(Signal::Traces, b"too big").is_err());
    assert_eq!(by_size.dropped(), 1);
    assert_eq!(usage::measure(&root).files, 2);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn caps_count_every_file_in_the_spool() {
    let root = scratch("usage");
    fs::create_dir_all(root.join("failed/traces")).unwrap();
    fs::write(root.join("failed/traces/x.pb"), b"12345").unwrap();
    fs::write(root.join("stray"), b"123").unwrap();
    let used = usage::measure(&root);
    assert_eq!((used.files, used.bytes), (2, 8));
    assert_eq!(usage::measure(&root.join("missing")).files, 0);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn names_are_unique() {
    let mut names: Vec<String> = (0..1000).map(|_| name::unique()).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 1000);
}
