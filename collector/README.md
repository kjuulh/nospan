# nospan collector configs

Stock OpenTelemetry Collector configs (design §3.3(c), D10). Targets
`otelcol-contrib` **v0.167.0**, or the minimal distro in [`ocb/`](ocb/manifest.yaml).

| File | Role |
|---|---|
| `forwarder.yaml` | Base: OTLP/HTTP on `127.0.0.1:4318`, persistent queues, one upstream (A), no auth header |
| `upstream-a-auth.yaml` | Overlay: sends `UPSTREAM_A_AUTHORIZATION` to upstream A |
| `upstream-b.yaml` | Overlay: second upstream B with its auth header; restates the `*/out` exporter lists |
| `redaction.yaml` | Defence-in-depth `redaction` processor (§2.3 rules) |
| `spanmetrics.yaml` | RED metrics from CLI spans |
| `archive.yaml` | OTLP JSON lines archive via the `file` exporter |
| `ingest.yaml` | ai-workstation host ingest (M4): loopback `:4319`, no auth (accepted risk), `transform/verify`, redaction required |
| `validate.sh` | `otelcol-contrib validate` on every combination below |
| `fetch-otelcol.sh` | Extracts the pinned v0.167.0 binary from the official image (CI uses it) |

## Run the forwarder

```sh
export UPSTREAM_A_ENDPOINT=https://otlp.example.com   # gets /v1/traces etc. appended
export FORWARDER_STATE_DIR=$HOME/.local/state/nospan-forwarder  # default /var/lib/nospan-forwarder

# One upstream, no auth:
otelcol-contrib --config collector/forwarder.yaml --config collector/redaction.yaml

# Upstream A with auth, plus a second upstream:
export UPSTREAM_A_AUTHORIZATION="Bearer [redacted:UPSTREAM_A_AUTHORIZATION]"
export UPSTREAM_B_ENDPOINT=https://otlp.other.example
export UPSTREAM_B_AUTHORIZATION="Bearer [redacted:UPSTREAM_B_AUTHORIZATION]"
otelcol-contrib --config collector/forwarder.yaml --config collector/upstream-a-auth.yaml \
  --config collector/upstream-b.yaml --config collector/redaction.yaml
```

Pieces compose with repeated `--config` flags; later files win. Maps merge,
**lists replace**, so fragments are written to add pipelines rather than edit
lists. The exception is `redaction.yaml`, which restates the three
`*/in` processor lists. `upstream-b.yaml` restates the `*/out` exporter lists, so no other fragment may restate them after it (none does today). Combinations that `validate.sh` checks:

```sh
forwarder.yaml
forwarder.yaml redaction.yaml
forwarder.yaml spanmetrics.yaml
forwarder.yaml archive.yaml
forwarder.yaml redaction.yaml spanmetrics.yaml archive.yaml
forwarder.yaml upstream-a-auth.yaml
forwarder.yaml upstream-b.yaml      # needs UPSTREAM_B_ENDPOINT
forwarder.yaml upstream-a-auth.yaml upstream-b.yaml redaction.yaml [ingest.yaml] spanmetrics.yaml archive.yaml
forwarder.yaml redaction.yaml ingest.yaml [spanmetrics.yaml] [archive.yaml]
```

How data flows: `<signal>/in` (memory limiter, redaction, host detection)
→ `forward` connector → `<signal>/out` (one `otlp_http/*` exporter per
upstream). Each exporter has its own on-disk queue, so a slow or offline
upstream doesn't hold up the others, and queued data survives restarts. The
queue retries indefinitely and is bounded at 5000 batches per exporter and signal.
`spanmetrics.yaml` and `archive.yaml` tap the `forward` hub.

To add a third upstream, copy `upstream-b.yaml` to a new fragment with its own
exporter name and env vars, and list all three exporters in the `*/out`
pipelines (lists replace). Note a collector can't remove an exporter by
overlay, which is why `forwarder.yaml` has only upstream A and no auth header.

## Point CLIs at it

```sh
export OTEL_EXPORTER_OTLP_ENDPOINT=http://127.0.0.1:4318
```

That's all a nospan tool (or any OTel SDK) needs. Credentials stay in the
forwarder; the processes never see them. Export to loopback takes
milliseconds, so the flush at exit doesn't wait on slow upstreams.

## Ingest trust marker (M4 D3)

`ingest.yaml` listens on loopback `:4319` with no token or socket. Sandboxes
share the host network, so a Run can post there directly and skip the
host ingester. `transform/verify` runs on every `*/in` pipeline right after
`memory_limiter`. It deletes any incoming `workstation.verified`, then sets
the resource attribute to:

- `host-stamped` when `workstation.task.id` is present and non-empty (the
  host stamps it on every resource it sends);
- `unverified` otherwise.

A direct sender that forges `workstation.task.id` gets `host-stamped`. The
collector can't tell it apart; that is the accepted risk (design §3.8). The
marker is only a hint for direct posts that don't forge the id.

## Validate

```sh
OTELCOL=/path/to/otelcol-contrib collector/validate.sh
```

CI runs it against the binary of `docker.io/otel/opentelemetry-collector-contrib:0.167.0`.
That image has no shell, so `fetch-otelcol.sh` pulls the layer holding the binary by
digest and checks its sha256:

```sh
collector/fetch-otelcol.sh /tmp/otelcol && OTELCOL=/tmp/otelcol/otelcol-contrib collector/validate.sh
```

## Component stability (v0.167.0)

- Stable: `otlp` receiver, `otlp_http` exporter, `transform` processor.
- Beta: `memory_limiter`, `resource_detection`, `file_storage`,
  `forward`, `redaction` (traces).
- **Alpha:** `redaction` for logs and metrics, `span_metrics` connector,
  `filter` processor, `file` exporter.

v0.167.0 renamed components to snake_case (`otlphttp` → `otlp_http`,
`spanmetrics` → `span_metrics`, `resourcedetection` → `resource_detection`).
The old names still work as deprecated aliases. The `batch` processor is
deprecated, so batching is configured on each exporter's `sending_queue.batch`.

## Limits of collector redaction

It sees attributes (span, event, log, data point) and map log bodies only:
not resource attributes, span names, status messages or string log bodies.
It masks whole regex matches, has no entropy heuristic, and turns a masked
array into its JSON string. The libraries remain the primary control (§2.1).
