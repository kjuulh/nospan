//! Ends the invocation span when the tool panics.

use std::sync::Arc;

use crate::state::{Outcome, State};

/// Chains a panic hook after the existing one. Only a panic on the thread
/// that called `init` ends the span; panics caught on worker threads do not.
pub(crate) fn install(state: Arc<State>) {
    let main = std::thread::current().id();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        previous(info);
        if std::thread::current().id() == main {
            state.finish(Outcome::Panic);
        }
    }));
}
