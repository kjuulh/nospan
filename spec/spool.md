# Spool format

A spool is a directory of OTLP/HTTP request bodies, one per file. The Rust
and Go libraries write it; `nospan ship`, `nospan bundle` and host ingesters
read it. Both libraries must follow this file exactly.

## Enabling

- `NOSPAN_SPOOL=<dir>` turns the spool on. It counts as a destination
  (design §3.2), so it enables telemetry on its own.
- With no OTLP endpoint, every batch goes to the spool (export mode b).
- With an OTLP endpoint too, batches go to the network and the spool only
  receives batches that fail to send (spill, below).
- Nothing is created until the first batch is written. Without
  `NOSPAN_SPOOL` the libraries never touch the file system.

## Layout

```
<spool>/
  traces/<unix_nanos>-<pid>-<rand>.pb
  logs/<unix_nanos>-<pid>-<rand>.pb
  metrics/<unix_nanos>-<pid>-<rand>.pb
  failed/<signal>/...        written by `nospan ship` only
```

- `unix_nanos`: wall-clock time of the write in nanoseconds since the Unix
  epoch, decimal, no padding (19 digits until the year 2286).
- `pid`: the writer's process id, decimal.
- `rand`: 16 lowercase hex characters. It only has to make the name unique
  together with the time and pid; it is not a secret. Each library may build
  it from the clock, the pid and a per-process counter.
- File names sort by write time, so readers can process oldest first.

## File content

- Exactly one **uncompressed** OTLP/HTTP protobuf request body:
  `ExportTraceServiceRequest` in `traces/`, `ExportLogsServiceRequest` in
  `logs/`, `ExportMetricsServiceRequest` in `metrics/`.
- The bytes are what the SDK's OTLP HTTP exporter would POST, captured by a
  custom HTTP client. There is no extra framing and no header.
- Request headers (including `OTEL_EXPORTER_OTLP_HEADERS`) are never
  written.

## Writing

1. Create the signal directory if missing, with mode `0700` (the spool root
   too, if it is missing). Existing directories keep their mode: the spool
   may be a bind mount owned by someone else.
2. Create `<name>.tmp` in the signal directory with create-exclusive
   (`O_CREAT|O_EXCL`, so an existing file or symlink fails the write) and
   mode `0600`. Write the body and close it.
3. Rename `<name>.tmp` to `<name>.pb`. The rename is atomic within the
   directory, so readers never see a partial `.pb`.
4. On any error, remove the `.tmp` and count the batch as dropped.

Readers must ignore every name that does not end in `.pb`. A `.tmp` older
than one hour is a leftover from a crashed writer and may be deleted.

## Caps

Fixed limits, not settings:

| Cap | Value |
|---|---|
| Total bytes | 64 MiB (67,108,864 bytes) |
| Total files | 10,000 |

- Both caps cover every regular file under the spool, in all
  subdirectories (including `failed/` and leftover `.tmp` files).
- Before each write, the writer counts what is already there. If the new
  file would take the spool over either cap, the batch is **dropped** and a
  per-process drop counter goes up. Nothing that is already spooled is
  deleted to make room.
- The check is best effort when several processes write at once: each
  writer counts before its own write, so concurrent writers can overshoot by
  their in-flight batches.

## Spill on failure

When both an OTLP endpoint and `NOSPAN_SPOOL` are set, the network client
is wrapped:

- 2xx: delivered, nothing is spooled.
- Network error (no response), `429` or any `5xx`: the request body is
  written to the spool, and the exporter is told the batch was delivered,
  so it does not retry and the data is not spooled twice. If the spool is
  full, the batch is dropped and counted, and the original error is returned.
- Any other status (`4xx` except `429`): the collector rejected the data, and
  a replay would be rejected too. It is not spooled.

## Shipping

`nospan ship <dir> --endpoint <url>` replays files:

- POST the body to `<url>/v1/<signal>` with
  `Content-Type: application/x-protobuf`.
- 2xx: delete the file.
- Network error, `429` or `5xx`: keep the file for the next run.
- Any other `4xx`: move the file to `<spool>/failed/<signal>/`.

`nospan ship <bundle>` replays a bundle file with the same status rules, in
record order, but never modifies the bundle:

- The whole bundle is validated before anything is sent; a malformed
  bundle sends nothing.
- A run stops at the first network error, `429` or `5xx`. That record and
  every later one count as kept.
- `--failed-out <file>` writes every record that wasn't delivered
  (rejected, retryable or not tried), as a new bundle in the same format and
  the same way (`.tmp`, mode `0600`, rename). It's written even when empty,
  so a stale file from an earlier run never survives. It must not be the
  input bundle.
- The exit status is 1 if any record wasn't delivered.

## Bundle

`nospan bundle <dir> -o <file>` packs a spool into one plain file to carry
to another machine. There's no compression, by operator decision.

```
bundle  = magic *record
magic   = "NOSPANB1"                      ; 8 ASCII bytes
record  = signal length body
signal  = %x01 (traces) / %x02 (logs) / %x03 (metrics)    ; 1 byte
length  = 4 bytes, unsigned big-endian, at most 67,108,864 (64 MiB)
body    = <length> bytes: one spool file's content, unchanged
```

- Records hold the finished `.pb` files from `traces/`, `logs/` and
  `metrics/` (not `failed/`), in that signal order, oldest first within a
  signal. A bundle with no records (magic only) is valid.
- Readers reject the whole file, with an error naming the byte offset,
  when the magic is wrong, a record's signal is unknown, a length is over
  the cap, or the file ends inside a record. The file must end exactly
  after the last record.
- The bundle is written as `<file>.tmp` (create-exclusive, mode `0600`)
  and renamed into place. Source files are deleted only with `--remove`,
  and only after the rename succeeded.

Ingesters must treat spool content as untrusted input (design §3.8): decode
and validate every file, and apply their own caps.
