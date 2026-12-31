//! The bundle record format: round trip and rejection of bad input.

use nospan_cli::{
    bundle::{
        FormatError, Reader,
        format::{MAGIC, MAX_RECORD, Record, write_magic, write_record},
    },
    spool::Signal,
};

fn read_all(bytes: &[u8]) -> Result<Vec<Record>, FormatError> {
    Reader::new(bytes)?.collect()
}

fn bundle_of(records: &[(u8, &[u8])]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    for (code, body) in records {
        out.push(*code);
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(body);
    }
    out
}

#[test]
fn round_trips_records_in_order() {
    let mut out = Vec::new();
    write_magic(&mut out).expect("magic");
    write_record(&mut out, Signal::Traces, b"t").expect("t");
    write_record(&mut out, Signal::Metrics, b"").expect("m");
    write_record(&mut out, Signal::Logs, b"log").expect("l");
    assert_eq!(out, bundle_of(&[(1, b"t"), (3, b""), (2, b"log")]));
    let records = read_all(&out).expect("read");
    let got: Vec<(Signal, &[u8])> = records.iter().map(|r| (r.signal, &r.body[..])).collect();
    assert_eq!(
        got,
        [
            (Signal::Traces, &b"t"[..]),
            (Signal::Metrics, b""),
            (Signal::Logs, b"log")
        ]
    );
    assert!(read_all(MAGIC).expect("empty").is_empty());
}

#[test]
fn rejects_missing_or_wrong_magic() {
    assert!(matches!(read_all(b""), Err(FormatError::BadMagic)));
    assert!(matches!(read_all(b"NOSPAN"), Err(FormatError::BadMagic)));
    assert!(matches!(read_all(b"NOSPANB2"), Err(FormatError::BadMagic)));
}

#[test]
fn rejects_truncated_records() {
    let full = bundle_of(&[(1, b"abcd")]);
    for cut in [9, 12, 13, 16] {
        let err = read_all(&full[..cut]).expect_err("truncated");
        assert!(
            matches!(err, FormatError::Truncated { .. }),
            "cut {cut}: {err}"
        );
    }
    let err = read_all(&full[..12]).expect_err("truncated");
    assert_eq!(err.to_string(), "bundle is truncated at byte 12");
}

#[test]
fn rejects_unknown_signals() {
    for code in [0, 4, 255] {
        let err = read_all(&bundle_of(&[(1, b"ok"), (code, b"x")])).expect_err("unknown");
        assert!(
            matches!(err, FormatError::UnknownSignal { code: c, offset: 15 } if c == code),
            "{err}"
        );
    }
}

#[test]
fn caps_record_size_without_allocating_it() {
    let mut bytes = MAGIC.to_vec();
    bytes.push(1);
    bytes.extend_from_slice(&(MAX_RECORD as u32 + 1).to_be_bytes());
    let err = read_all(&bytes).expect_err("too large");
    assert!(
        matches!(err, FormatError::TooLarge { offset: 8, .. }),
        "{err}"
    );
    let mut bytes = MAGIC.to_vec();
    bytes.push(2);
    bytes.extend_from_slice(&(MAX_RECORD as u32).to_be_bytes());
    let err = read_all(&bytes).expect_err("claims 64 MiB, has none");
    assert!(
        matches!(err, FormatError::Truncated { offset: 13 }),
        "{err}"
    );
    let big = vec![0u8; MAX_RECORD + 1];
    assert!(write_record(&mut Vec::new(), Signal::Traces, &big).is_err());
}

#[test]
fn signal_codes() {
    let codes: Vec<u8> = Signal::ALL.iter().map(|s| s.code()).collect();
    assert_eq!(codes, [1, 2, 3]);
    assert_eq!(Signal::from_code(2), Some(Signal::Logs));
    assert_eq!(Signal::from_code(0), None);
    assert_eq!(Signal::from_code(4), None);
}
