//! Why a `ship` run is incomplete, as reported in the error message.

use nospan_cli::ship::Report;

#[test]
fn complete_when_nothing_was_kept_or_rejected() {
    let report = Report {
        shipped: 3,
        ..Report::default()
    };
    assert_eq!(report.outcome(), Ok(()));
}

#[test]
fn a_stop_reason_wins_over_rejections() {
    let report = Report {
        kept: 2,
        failed: 1,
        stopped: Some("HTTP 503".to_owned()),
        ..Report::default()
    };
    let message = report.outcome().unwrap_err();
    assert_eq!(message, "stopped on a retryable error: HTTP 503");
}

#[test]
fn rejections_are_counted() {
    let report = Report {
        failed: 2,
        ..Report::default()
    };
    assert_eq!(report.outcome().unwrap_err(), "2 rejected by the endpoint");
}
