//! Its own test binary: the panic hook is process-wide.

mod support;

use nospan::Config;
use support::{Collector, int, string};

#[test]
fn panic_on_the_init_thread_ends_the_span() {
    let collector = Collector::start();
    let tel = nospan::init_with_env(Config::new("demo", "1"), collector.env(&[]));
    let result = std::panic::catch_unwind(|| panic!("boom"));
    assert!(result.is_err());

    let spans = collector.spans();
    assert_eq!(spans.len(), 1, "flushed by the hook, before finish");
    assert_eq!(int(&spans[0].attributes, "process.exit.code"), Some(101));
    assert_eq!(
        string(&spans[0].attributes, "error.type").as_deref(),
        Some("panic")
    );
    let _ = tel.finish(0);
    assert_eq!(
        collector.spans().len(),
        1,
        "finish after the hook is a no-op"
    );
}
