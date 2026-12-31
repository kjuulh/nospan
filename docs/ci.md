# Using nospan in CI

Goal: every nospan-instrumented tool run by a pipeline joins **one trace per
pipeline run**, and the telemetry reaches your backends even from runners
without network access.

> `nospan traceparent`, `ship`, `bundle` and `exec` belong to the companion
> CLI (design §12). See also [`spec/spool.md`](../spec/spool.md).

## 1. Mint a parent context once

`nospan traceparent` prints a fresh W3C `TRACEPARENT`
(`00-<32 hex trace id>-<16 hex span id>-01`). Mint it in the first step and
hand it to every later step. Each instrumented tool then becomes a span in
that trace. If `TRACEPARENT` is already set (for example by a parent
pipeline), the new value keeps its trace id and sampling decision.

To make reruns of a pipeline land in the same trace, derive the trace id
from the run, e.g.
`nospan traceparent --trace-id "$(printf %s "$RUN_URL" | sha256sum | cut -c1-32)"`.

## 2. Choose where data goes

- **Runner can reach a collector:** set
  `OTEL_EXPORTER_OTLP_ENDPOINT` to a nospan forwarder
  ([`collector/`](../collector/README.md)). Keep upstream credentials in the
  forwarder, not in pipeline secrets.
- **Offline or sandboxed runner:** set `NOSPAN_SPOOL` to a directory in the
  workspace. Tools write OTLP request files there and make no network calls.
  At the end, either:
  - `nospan ship <dir> --endpoint <url>` from a step that has network
    (ideally to a forwarder), or
  - `nospan bundle` the spool into one file, upload it as an artifact, and
    ship it later from a connected machine.

  `ship` deletes delivered files and keeps retryable ones, so rerunning it is
  safe. It exits 1 while files remain. Without `--endpoint` it uses the
  standard `OTEL_EXPORTER_OTLP_*` endpoint, headers and timeout. If you
  must send auth headers from CI, put them in `OTEL_EXPORTER_OTLP_HEADERS`
  from a secret. With both an endpoint and `NOSPAN_SPOOL` set, batches that fail to
  send are spilled to the spool and can be shipped later.

## 3. Wrap uninstrumented steps

`nospan exec -- <cmd> [args…]` runs a command in a span of its own (named
after the executable), joined to `TRACEPARENT`, and passes the command's
stdin, stdout, stderr and exit code through. Instrumented tools run under
it nest under that span. Arguments aren't recorded unless you pass
`--capture redacted`. Without an endpoint or a spool it just runs the
command.

## Woodpecker

Steps share the workspace but not their environment, so pass the context
through a file.

```yaml
steps:
  trace:
    image: <image with nospan>
    commands:
      - nospan traceparent > .traceparent

  build:
    image: <image with your tools>
    environment:
      NOSPAN_SPOOL: .nospan-spool        # offline-safe; or OTEL_EXPORTER_OTLP_ENDPOINT
    commands:
      - export TRACEPARENT="$(cat .traceparent)"
      - mytool build
      - nospan exec -- make test         # uninstrumented: wrapped in a span

  ship:
    image: <image with nospan>
    environment:
      OTLP_ENDPOINT: http://forwarder.internal:4318
    commands:
      - nospan ship .nospan-spool --endpoint "$OTLP_ENDPOINT"
    when:
      - status: [success, failure]       # ship even if the build failed
```

## GitHub Actions

`$GITHUB_ENV` carries the context to every later step of the job.

```yaml
jobs:
  build:
    runs-on: ubuntu-latest
    env:
      NOSPAN_SPOOL: ${{ github.workspace }}/.nospan-spool
    steps:
      - name: Trace context
        run: echo "TRACEPARENT=$(nospan traceparent)" >> "$GITHUB_ENV"
      - run: mytool build
      - run: nospan exec -- make test
      - name: Ship telemetry
        if: always()
        run: nospan ship "$NOSPAN_SPOOL" --endpoint "${{ vars.OTLP_ENDPOINT }}"
```

For several jobs, mint the value in one job, expose it as a job output, and
set `TRACEPARENT` from `needs.<job>.outputs` in the others.

## Notes

- `TRACEPARENT` alone exports nothing; a step also needs an endpoint or a
  spool (design §3.2).
- Never put tokens in `TRACESTATE` or `BAGGAGE`. Env vars are visible to
  child processes and are logged by some CI systems.
- `nospan exec` exits 127 when the command isn't found and 128+n when
  signal n killed it, as a shell does, so step failure logic is unchanged.
