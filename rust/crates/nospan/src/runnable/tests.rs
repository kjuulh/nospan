use std::{fs, io::ErrorKind, os::unix::fs::PermissionsExt, path::Path, process::Command};

use super::check;

/// A fresh directory holding `tool` (executable) and `plain` (not).
fn dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nospan-runnable-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    for (file, mode) in [("tool", 0o755), ("plain", 0o644)] {
        let path = dir.join(file);
        fs::write(&path, "#!/bin/sh\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
    }
    dir
}

fn kind(cmd: &Command) -> Option<ErrorKind> {
    check(cmd).err().map(|e| e.kind())
}

#[test]
fn paths_with_a_slash_are_checked_as_given() {
    let dir = dir("slash");
    assert_eq!(kind(&Command::new(dir.join("tool"))), None);
    assert_eq!(
        kind(&Command::new(dir.join("missing"))),
        Some(ErrorKind::NotFound)
    );
    assert_eq!(
        kind(&Command::new(dir.join("plain"))),
        Some(ErrorKind::PermissionDenied)
    );
    assert_eq!(kind(&Command::new(&dir)), Some(ErrorKind::PermissionDenied));
}

#[test]
fn relative_paths_start_in_the_commands_directory() {
    let dir = dir("relative");
    let mut cmd = Command::new("./tool");
    cmd.current_dir(&dir);
    assert_eq!(kind(&cmd), None);
}

#[test]
fn bare_names_search_the_commands_own_path() {
    let dir = dir("search");
    let mut found = Command::new("tool");
    found.env("PATH", format!("/nonexistent:{}", dir.display()));
    assert_eq!(kind(&found), None);

    let mut denied = Command::new("plain");
    denied.env("PATH", &dir);
    assert_eq!(kind(&denied), Some(ErrorKind::PermissionDenied));

    let mut missing = Command::new("tool");
    missing.env("PATH", "/nonexistent");
    assert_eq!(kind(&missing), Some(ErrorKind::NotFound));
}

#[test]
fn bare_names_fall_back_to_the_process_path() {
    assert!(Path::new("/bin/sh").exists());
    assert_eq!(kind(&Command::new("sh")), None);
}
