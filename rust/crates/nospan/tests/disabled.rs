//! Zero-config: without a destination nothing starts. Its own test binary,
//! so no other test's threads are counted.

use std::process::Command;

use nospan::Config;

fn threads() -> usize {
    std::fs::read_dir("/proc/self/task").map_or(0, |tasks| tasks.count())
}

#[test]
fn no_destination_means_no_threads_no_env_changes() {
    let before = threads();
    let env = |key: &str| {
        (key == "TRACEPARENT")
            .then(|| "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01".to_owned())
    };
    let tel = nospan::init_with_env(Config::new("demo", "1"), env);
    assert!(!tel.is_enabled());
    assert_eq!(threads(), before);
    assert!(nospan::child_env().is_empty());

    let mut cmd = Command::new("true");
    nospan::propagate(&mut cmd);
    assert_eq!(cmd.get_envs().count(), 0);
    let _ = tel.finish(0);
}
