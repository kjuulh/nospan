//! Makes the invocation context the fallback OTel context on every thread.
//!
//! tracing-opentelemetry parents a contextual root span on `Context::current()`,
//! which is thread-local: only the thread that called `init` holds the
//! invocation span. [`Attach`] runs before the other layers and, when no OTel
//! span is active, attaches the invocation context while the span or event is
//! created; [`Detach`] runs after them and drops it. Explicit parents and
//! explicit roots (`parent: None`) are left alone. The choice itself is
//! [`live::current_or`], shared with the rest of the crate.

use std::cell::RefCell;

use opentelemetry::{Context, ContextGuard};
use tracing::{Event, Subscriber, span};
use tracing_subscriber::layer::{self, Layer};

use crate::live;

thread_local! {
    /// One entry per `Attach` call on this thread, popped by `Detach`.
    static GUARDS: RefCell<Vec<Option<ContextGuard>>> = const { RefCell::new(Vec::new()) };
}

pub(super) struct Attach(pub Context);

pub(super) struct Detach;

impl Attach {
    fn push(&self, contextual: bool) {
        // Re-attaching an already current context changes nothing.
        let guard = contextual.then(|| live::current_or(Some(self.0.clone())).attach());
        GUARDS.with(|guards| guards.borrow_mut().push(guard));
    }
}

fn pop() {
    let guard = GUARDS.with(|guards| guards.borrow_mut().pop());
    drop(guard);
}

impl<S: Subscriber> Layer<S> for Attach {
    fn on_new_span(&self, attrs: &span::Attributes<'_>, _: &span::Id, _: layer::Context<'_, S>) {
        self.push(attrs.is_contextual());
    }

    fn on_event(&self, event: &Event<'_>, _: layer::Context<'_, S>) {
        self.push(event.is_contextual());
    }
}

impl<S: Subscriber> Layer<S> for Detach {
    fn on_new_span(&self, _: &span::Attributes<'_>, _: &span::Id, _: layer::Context<'_, S>) {
        pop();
    }

    fn on_event(&self, _: &Event<'_>, _: layer::Context<'_, S>) {
        pop();
    }
}
