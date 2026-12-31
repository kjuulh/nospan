//! Shared test helpers.
#![allow(dead_code)]

pub mod stub;

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

/// A fresh, empty directory under the target dir, unique per test name.
pub fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

/// Writes `<spool>/<signal>/<name>` with `body`, creating the directory.
pub fn put(spool: &Path, signal: &str, name: &str, body: &[u8]) -> PathBuf {
    let dir = spool.join(signal);
    fs::create_dir_all(&dir).expect("create signal dir");
    let path = dir.join(name);
    fs::write(&path, body).expect("write spool file");
    path
}

/// Runs the built `nospan` binary with a clean environment plus `env`.
pub fn nospan(args: &[&str], env: &[(&str, &str)]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nospan"))
        .args(args)
        .env_clear()
        .envs(env.iter().copied())
        .output()
        .expect("run nospan")
}

/// An environment lookup over fixed pairs.
pub fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
    let pairs: Vec<(String, String)> = pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    move |key| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
}
