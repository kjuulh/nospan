# Design: OpenTelemetry for CLI tools (Rust + Go)

Status: accepted 2026-12-31. The operator approved every recommendation in §5 and picked the name **nospan**.
`<name>` below means `nospan`, and `<NAME>_` means `NOSPAN_`. Go module path: `go.kjuulh.io/nospan`.
Research date: 2026-12-31. Every version and status below was checked against the upstream source on that date.

---

## 0. Summary

- **What we build:** two thin libraries, one Rust crate and one Go module. They turn a CLI invocation into one OTel trace span plus correlated logs (and later metrics). They join a parent trace through the **standard `TRACEPARENT`/`TRACESTATE`/`BAGGAGE` environment variables** and export through **standard OTLP**. A small companion CLI (`<name> ship|bundle|exec|traceparent`) handles spooled data and wraps uninstrumented commands.
- **Standards first:**
  - Context: the OTel "Environment Variables as Context Propagation Carriers" spec, **Stable since spec v1.63.0 (2026-11)**.
  - Attributes: the CLI and process semantic conventions.
  - Config: the standard `OTEL_*` SDK env vars.
  - Wire format: OTLP/HTTP protobuf.
  - Fan-out and durable forwarding: a stock **OpenTelemetry Collector**. We don't build a custom daemon or protocol.
- **Zero-config is fully inert:** no exporter, thread, file or socket unless a destination is configured. Incoming `TRACEPARENT` still reaches child processes through normal env inheritance.
- **Export modes:**
  1. direct OTLP with a bounded flush at exit;
  2. a local spool directory of OTLP request files, shipped or bundled later;
  3. a local collector (forwarder) that fans out to several upstreams.
- **Redaction is safe by default.**
  - Captured: the command path (`tool deploy apply`) and the *names* of flags that were set.
  - Never captured by default: argument values, positional args, env values or stdout/stderr.
  - Opt-in: per-flag allowlisting, plus a pattern-redacted full-argv mode.
- **ai-workstation:** the host creates the "run" span and injects `TRACEPARENT` plus a per-run **spool directory** (bind mount) into the sandbox. After the run, it ingests the files as **untrusted data** and stamps workspace/agent identity itself. No OTLP endpoint and no credentials enter the sandbox.
- **The operator's `OTEL_TRACE_ID` idea** maps onto `TRACEPARENT` (§3.4). We recommend not adding `OTEL_TRACE_ID`.

---

## 1. Prior art (research findings)

### 1.1 Env-var context propagation (spec)

`specification/context/env-carriers.md`:
- History: Beta, then RC (2026-07), then **Stable** (#5389, released in spec v1.63.0, 2026-11-23). The current spec is v1.64.0.
- The carrier is format-agnostic. The W3C TraceContext propagator uses key `traceparent`, which normalizes to **`TRACEPARENT`**; likewise `TRACESTATE`, and `BAGGAGE` for the baggage propagator.
- Key normalization: uppercase; non-`[A-Z0-9_]` characters become `_`; a leading digit gets a `_` prefix. `Get` reads only normalized names.
- Implementations MUST NOT spawn processes. Guidance:
  - extract at startup;
  - never mutate your own environment;
  - copy the env and inject into the copy for each child;
  - env vars are not for sensitive data and are visible to other processes in multi-tenant setups.
- **Go:** `go.opentelemetry.io/contrib/propagators/envcar` (v0.73.0). `Carrier{SetEnvFunc}`: `Get` reads `os.Getenv(normalized)`; `Set` writes through a callback, so we can target an `exec.Cmd.Env` copy.
- **Rust:** **no upstream carrier yet.**
  - Issue opentelemetry-rust#3285 is open.
  - PRs #3521, #3574 and #3587 were closed unmerged.
  - PR #3839 (an `experimental_propagation_env_carrier` feature with `EnvExtractor`/`EnvInjector`/`inject_into_command`) was closed unmerged on 2026-10-30.
  - So the Rust library ships a ~60-line carrier (an `Extractor`/`Injector` over env with spec normalization) and drops it once upstream lands one.

### 1.2 SDK env configuration (`OTEL_*`)

From `configuration/sdk-environment-variables.md`:
- `OTEL_SDK_DISABLED`, `OTEL_SERVICE_NAME`, `OTEL_RESOURCE_ATTRIBUTES`, `OTEL_PROPAGATORS` (default `tracecontext,baggage`).
- `OTEL_TRACES_EXPORTER`, `OTEL_METRICS_EXPORTER`, `OTEL_LOGS_EXPORTER` (`otlp` | `console` | `none`; **default `otlp`**).
- `OTEL_EXPORTER_OTLP_{,TRACES_,METRICS_,LOGS_}{ENDPOINT,HEADERS,PROTOCOL,TIMEOUT,COMPRESSION,…}`.
- `OTEL_BSP_*` and `OTEL_BLRP_*`, plus `OTEL_TRACES_SAMPLER` (default `parentbased_always_on`).
- `OTEL_CONFIG_FILE` for declarative config, with deprecated `OTEL_EXPERIMENTAL_CONFIG_FILE`. Go has `contrib/otelconf` v0.28; Rust has no equivalent yet.

**Important deviation:** the spec default (`otlp` to `localhost:4318`) means a stock SDK makes network attempts when no env is set. The operator wants "no network when no env", so our libraries **opt in**. We build exporters only when a destination is set explicitly (§3.2). Third-party settings must not use the `OTEL_` prefix, so our few extra settings use `<NAME>_`.

### 1.3 opentelemetry-go (v1.48.0, 2026-12-03)

- Traces, metrics and **logs API+SDK are stable**; logs went stable in v1.47.0 (2026-10). The OTLP log exporters (`otlploghttp` v0.24.0) and the slog bridge `contrib/bridges/otelslog` (v0.21.1) are still pre-1.0.
- `sdktrace.NewBatchSpanProcessor`. Flush with `TracerProvider.ForceFlush(ctx)` / `Shutdown(ctx)`: the context deadline bounds the wait. The unreleased changelog also adds cancelling in-flight exports on ctx done for the metric exporters.
- `otlptracehttp` supports `WithHTTPClient(*http.Client)`, `WithTimeout` and `WithRetry`. It added **`http/json`** in v1.46, but **for traces only**; the log and metric HTTP exporters are protobuf-only.
- `os.Exit` skips deferred calls, so flushing must happen explicitly before exit.

### 1.4 opentelemetry-rust (0.33.1, 2026-10; still pre-1.0)

- `opentelemetry`, `opentelemetry_sdk`, `opentelemetry-otlp`, `opentelemetry-appender-tracing` 0.33.1; `tracing-opentelemetry` 0.34.0. MSRV 1.75.
- Since 0.28 the `BatchSpanProcessor`, `BatchLogProcessor` and `PeriodicReader` run on **their own background thread with no async runtime**. With OTLP they need `reqwest-blocking-client` (the default with `http-proto`) or `grpc-tonic`. Export timeouts belong to the exporter (`OTEL_EXPORTER_OTLP_TIMEOUT`).
- `SdkTracerProvider::shutdown_with_timeout(Duration)` and `force_flush()` exist, with equivalents for the logger and meter providers. `std::process::exit` skips `Drop`, so we need an explicit finish call.
- The OTLP HTTP exporter takes a custom client via `with_http_client<T: opentelemetry_http::HttpClient>`. It supports `Protocol::HttpJson` and `HttpBinary`.

### 1.5 Existing CLI tracing tools and semconv

- **otel-cli** (equinix-labs, ~730★, last release v0.4.5 in 2024-04, still committed to):
  - `otel-cli exec -- cmd` wraps a command in a span, reads and propagates `TRACEPARENT`, and can template `{{traceparent}}` into args.
  - Escape hatches: `--tp-carrier` file, `--force-trace-id` / `OTEL_CLI_FORCE_TRACE_ID`.
  - `server json` gives a local sink.
  - This is the closest prior art for our `exec` subcommand, and evidence that `TRACEPARENT` is the de-facto CI/CLI carrier.
- **CLI semconv** (`docs/cli/cli-spans.md`, status Development, semconv v1.46.0):
  - Callee span `cli.execute`, kind `INTERNAL`; caller span kind `CLIENT`.
  - Span name `{process.executable.name}`, or a documented low-cardinality alternative.
  - Required: `process.executable.name`, `process.exit.code`, `process.pid`, and `error.type` iff the exit code is not 0.
  - Recommended: `process.command_args` ("SHOULD NOT be collected by default unless there is sanitization that excludes sensitive data") and `process.executable.path`.
  - Status is Error iff the exit code is not 0. Context propagation for CLIs is still a TODO upstream (semconv#1612), which this design fills with the env-carrier spec.
- **Process registry** (all attributes RC): `process.command`, `process.command_line` (same SHOULD-NOT-by-default warning), `process.args_count`, `process.environment_variable.<key>`, `process.parent_pid`, `process.working_directory`, `process.interactive`, `process.owner`, `process.user.*`, `process.exit.time`, and others.
- **CI/CD semconv:** `cicd.pipeline.name`, `cicd.pipeline.run.id`, `cicd.pipeline.task.name`, `cicd.pipeline.task.run.id`, `cicd.worker.*` and others. We set them when a known CI env is detected (M5); they're optional.
- **Redaction precedent in semconv:** for `url.full`, credentials become `REDACTED:REDACTED@` and sensitive query keys (`X-Amz-Signature`, `sig`, `Signature`, `X-Goog-Signature`, …) get the value `REDACTED` while the key is kept. We reuse the literal `REDACTED`.

### 1.6 Short-lived processes: not losing telemetry

| Technique | Pro | Con |
|---|---|---|
| Synchronous flush with deadline at exit (batch processor, then `shutdown(timeout)`) | standard, simple | adds up to the deadline to exit when upstream is slow or down; data lost if the deadline expires |
| Simple/sync processor (export per span end) | nothing buffered | network round trip on the hot path for every span |
| Local agent/forwarder on loopback (OTel Collector) | export to localhost is ~ms; the collector retries, buffers (`sending_queue` + `file_storage` persistent queue) and fans out | someone runs a daemon |
| Spool file per process, shipped later | zero network at runtime; survives offline and sandboxes without network | needs a shipper; delayed visibility |

Recommendation: batch processor, explicit finish with a short deadline (default 2 s, or `OTEL_EXPORTER_OTLP_TIMEOUT` if set), pointed at **a local collector or a spool**. If spool is configured, "spill on failure" writes undelivered batches there (M2).

### 1.7 Collector: fan-out, file, forwarding

- **Fan-out:** one pipeline can have several exporters, and each gets every batch, e.g. `exporters: [otlphttp/a, otlphttp/b, file]`.
- **Durability:** exporterhelper `sending_queue.storage: file_storage` (the `file_storage` extension is beta) persists queued batches across restarts.
- **File exporter** (contrib, alpha): `format: json|proto`, rotation, zstd. **otlpjsonfilereceiver** (contrib, alpha) reads OTLP JSON lines back in, with `delete_after_read` behind a feature gate.
- **OTLP file format spec** (`protocol/file-exporter.md`, *Development*): JSON lines, one export request per line.
- Other useful pieces:
  - `redactionprocessor` (beta for traces) for defence in depth;
  - `resourceprocessor` (beta) to stamp attributes;
  - `spanmetricsconnector` (alpha) to derive RED metrics from CLI spans;
  - `bearertokenauth` for per-client tokens;
  - an OCB custom build for a minimal distro.
- Collector releases are at v0.167.0.

---

## 2. Security and redaction (safe by default)

Threat: argv and env routinely hold tokens (`--token=…`, `-p hunter2`, `DATABASE_URL=postgres://u:pw@…`, `GITHUB_TOKEN`). Telemetry leaves the trust domain of the process.

### 2.1 Principles

1. **Structure over scrubbing.** We use the CLI framework's parse result (clap `ArgMatches`, cobra/pflag `Visit`) to record *which* flags were set, never their values unless allowlisted. Pattern scrubbing is only the fallback for the opt-in raw-argv mode.
2. **The tool author decides the ceiling; env can only lower it.** `<NAME>_CAPTURE` can reduce capture (for example to `off`) but never above what the code allows. This matters most in sandboxes, where the environment is set by a less-trusted party.
3. **Env values are never captured** unless the key is explicitly allowlisted in code *and* passes the sensitive-name check. Allowlisting `*TOKEN*` requires an explicit `force` API, which we document as unsafe.
4. **Values are scrubbed everywhere text leaves the process.** That covers the span status description, error messages, exception messages and log attributes, all through the same value scrubber.
5. **Defence in depth:** we ship a collector `redaction` processor config. It's never the primary control.
6. **Shared test vectors:** one JSON file of redaction cases that both languages test against (§6).

### 2.2 Capture levels (args)

| Level | Records | Default? |
|---|---|---|
| `off` | executable name and exit code only | |
| `names` | + command path (`tool deploy apply`), names of set flags (`<name>.cli.flags = ["--env","--dry-run"]`), `process.args_count` | **yes** |
| `allowlist` | + values of flags the author marked safe (`<name>.cli.flag.<flag> = value`), still passed through the value scrubber | |
| `redacted` | + full `process.command_args` with pattern redaction (§2.3) | opt-in, documented as best-effort |

Notes:
- Positional values are never recorded below `redacted`; they're often paths, hosts or secrets.
- The span name is the command path (`tool deploy apply`). The CLI semconv allows a documented low-cardinality alternative, and we document ours. `process.executable.name` is always set.

### 2.3 Pattern rules (used by `redacted` mode and the value scrubber)

- **Sensitive flag names** (case-insensitive, matched on the flag name with `-`, `_` and `.` normalized): `pass(word)?`, `pwd`, `secret`, `token`, `api[-_]?key`, `key` (exact or as a suffix), `auth(orization)?`, `credential(s)?`, `cookie`, `session`, `private`, `sig(nature)?`, `bearer`, `dsn`, `conn(ection)?[-_]?str(ing)?`, `cert(ificate)?[-_]?key`. The value is replaced with `REDACTED` in each form:
  - `--name=value`
  - `--name value` (in raw mode the next token is redacted)
  - `-n value`, only when the framework maps `-n` to a sensitive long name
- **URLs** in any value get userinfo redacted to `REDACTED:REDACTED@`, as semconv does. Values are redacted for the semconv query keys plus `token`, `access_token`, `api_key`, `apikey`, `key`, `password`, `secret` and `code`.
- **Known token shapes** in any value are replaced whole:
  - prefixes `ghp_`, `gho_`, `ghs_`, `github_pat_`, `glpat-`, `xox[abprs]-`, `sk-`, `AKIA`/`ASIA` + 16;
  - JWTs (`eyJ….….…`), PEM blocks, and `Bearer <…>` / `Basic <…>`.
- **Long high-entropy tokens** (≥ 32 chars, base64/hex charset, Shannon entropy over a threshold) are replaced. This heuristic is on in `redacted` mode.
- **Env assignments in args** (`FOO_TOKEN=…`, as in `env X=Y cmd`) are redacted using the name rules.

### 2.4 Captured vs not captured (default build, `names` level)

| Data | Captured | Attribute |
|---|---|---|
| executable name / path | yes / yes | `process.executable.name`, `process.executable.path` (home as `~`, no user name) |
| pid, parent pid | yes | `process.pid`, `process.parent_pid` |
| command path | yes | span name, `<name>.cli.command` |
| set flag names | yes | `<name>.cli.flags` |
| arg count | yes | `process.args_count` |
| flag / positional values | **no** (allowlist / redacted only) | |
| raw argv | **no** (`redacted` only) | `process.command_args` |
| exit code, error class | yes | `process.exit.code`, `error.type` (low-cardinality: `exit_<n>`, `panic`, `signal_<n>`, or a tool-provided class) |
| error message | scrubbed | span status description |
| duration, start/end | yes | span timing |
| env values | **no** (code allowlist only) | `process.environment_variable.<KEY>` |
| `OTEL_EXPORTER_OTLP_HEADERS`, any `*_HEADERS` | **never** | |
| working dir, user name, owner | **no** (allowlist; may contain PII) | `process.working_directory`, `process.owner` |
| interactive tty | yes | `process.interactive` |
| stdout/stderr content | **never** by the library | |
| app logs (tracing/slog) | yes, when logs are enabled; attributes scrubbed with the name rules | log records |
| baggage | propagated, **not** recorded as attributes | |
| service.name/version, host.name, `OTEL_RESOURCE_ATTRIBUTES` | yes | resource |

---

## 3. Architecture

### 3.1 Components

```
 parent (shell / CI / agent host)                         sinks
   │ TRACEPARENT, TRACESTATE, BAGGAGE                       ▲
   │ + OTEL_EXPORTER_OTLP_ENDPOINT | <NAME>_SPOOL           │ OTLP (fan-out, retry,
   ▼                                                        │ persistent queue)
 CLI using <name> lib ──(a) OTLP/HTTP direct───────────────►│
                      ──(b) spool dir (OTLP request files)──► <name> ship / bundle / host ingester ─► OTLP
                      ──(c) OTLP to localhost:4318──► local OTel Collector (forwarder) ─► upstream 1..n
 child CLIs: env copy with TRACEPARENT=<this span>
```

Deliverables:
- `<name>` Rust crate and Go module (the libraries).
- `<name>` CLI (Rust binary) with these subcommands:
  - `ship` replays spool files to an OTLP endpoint;
  - `bundle` packs a spool into one portable record file, uncompressed (operator decision; format in `spec/spool.md`);
  - `exec -- cmd` wraps uninstrumented commands, like `otel-cli exec`, using our redaction;
  - `traceparent` prints a fresh `TRACEPARENT`.
- `collector/`: example collector configs (forwarder with fan-out and persistent queue; ai-workstation ingest) and an optional OCB manifest for a minimal distro.

### 3.2 Enablement and zero-config

Resolution happens once at init and costs a few `getenv` calls (target < 50 µs):

1. `OTEL_SDK_DISABLED=true` → off.
2. Destination present:
   - `OTEL_EXPORTER_OTLP_ENDPOINT` or a signal-specific endpoint → direct OTLP (mode a/c);
   - `<NAME>_SPOOL=<dir>` → spool (mode b);
   - `OTEL_TRACES_EXPORTER=console` was planned as stderr debug output. Neither library implements it: like every value other than `otlp`, it turns that signal off (§10, §17). `OTEL_LOG_LEVEL=debug` prints export problems instead.

   Endpoint and spool together → direct OTLP, with spool as spill-over for batches that fail to export.
3. Otherwise **off**. Off means:
   - no providers, threads, HTTP client, files or sockets;
   - globals stay no-op, and the tracing layer / slog handler is a pass-through;
   - incoming `TRACEPARENT` is left untouched in the env, so children inherit it and still join the same trace (as siblings rather than children).

`TRACEPARENT` alone does **not** enable export; it's context, not a destination. Sampling follows `OTEL_TRACES_SAMPLER` (default `parentbased_always_on`): a parent with sampled flag `00` produces no spans, but context still propagates.

Settings we add, all prefixed `<NAME>_` (operator decision D5):
- `<NAME>_SPOOL`: spool directory.
- `<NAME>_CAPTURE`: `off|names|allowlist|redacted`, capped by the code's ceiling.

Everything else uses standard `OTEL_*`.

### 3.3 Export modes

- **(a) Direct OTLP.** OTLP/HTTP protobuf. The batch processor's queue sizes come from `OTEL_BSP_*`. `finish()` calls shutdown with a deadline (default 2 s, or `OTEL_EXPORTER_OTLP_TIMEOUT` if set). Rust uses `reqwest-blocking-client` on the processor thread, so it works inside or outside tokio; Go uses `net/http`. gRPC: Go honours `OTEL_EXPORTER_OTLP_PROTOCOL=grpc` for direct export since M5 (§13); spool files stay OTLP/HTTP bodies.
- **(b) Spool / bundle.**
  - **Format:** each file is exactly one **OTLP/HTTP protobuf request body** (`ExportTraceServiceRequest`, `ExportLogsServiceRequest` or `ExportMetricsServiceRequest`).
  - **Capture:** we write through the SDKs' own OTLP HTTP exporters with a custom HTTP client/RoundTripper that writes the body to disk instead of the network (`WithHTTPClient` in Go, `with_http_client` in Rust). So there's **no custom serialization**, the encoding is identical to what goes on the wire, and **replay is a plain POST**.
  - **Layout:** `<spool>/<signal>/<unix_nanos>-<pid>-<rand>.pb`, written as `.tmp` and then `rename`d atomically. The directory is 0700 and files 0600.
  - **Caps:** a size and count cap; when full, new data is dropped and counted.
  - `<name> ship <dir> --endpoint …` POSTs each file to `/v1/<signal>`. It deletes the file on 2xx, keeps it on retryable errors (429/5xx/network), and moves it to `failed/` on 4xx.
  - `<name> bundle` writes the spool as one plain record file (`NOSPANB1` magic, then `[signal][u32 length][body]` records) to carry to another machine, and `ship` replays it. The operator chose no tar and no compression, so the CLI needs no archive or codec dependencies; see `spec/spool.md`.
  - **Why not OTLP JSON lines** (the Development file-exporter spec, readable by `otlpjsonfilereceiver`)? Go only supports JSON for traces. A JSONL converter in `ship` is a cheap later addition (decision D4).
- **(c) Local forwarder.** We don't build a daemon. A stock OTel Collector config:
  - `otlp` receiver on `127.0.0.1:4318`, then `memory_limiter`, `batch` and optional `redaction`;
  - fans out to `otlphttp/<upstream-n>` (each with `sending_queue.storage: file_storage`) and optionally a `file` exporter archive.
  - CLIs then just set `OTEL_EXPORTER_OTLP_ENDPOINT=http://127.0.0.1:4318`.
  - This is the **recommended multi-upstream** setup. In-process fan-out is rejected: it multiplies exit latency and would put every upstream credential in every process env.

### 3.4 Parent → child context, and `OTEL_TRACE_ID`

- **Inject:** before spawning, the parent copies its env and sets `TRACEPARENT`/`TRACESTATE` (and `BAGGAGE`) from the *current* span.
  - Rust: `<name>::propagate(&mut Command)` (std and tokio), or `child_env()` for `env_clear()` users.
  - Go: `<name>.Inject(ctx, cmd *exec.Cmd)` via `envcar.Carrier{SetEnvFunc}`; it initializes `cmd.Env` from `os.Environ()` if nil.
  - The parent replaces any inherited `TRACEPARENT`, so the child becomes a child of the parent span rather than a sibling. Export config (`OTEL_*`, `<NAME>_SPOOL`) is inherited as normal env.
- **Extract:** once, at init, through the env carrier. The root span is a child of that remote context.
- **Shell scripts and CI** can create context with `<name> traceparent` (prints `00-<32hex>-<16hex>-01`), or wrap steps with `<name> exec`.
- **About `OTEL_TRACE_ID`:** `TRACEPARENT` = `00-{trace-id:32 hex}-{parent-span-id:16 hex}-{flags:2 hex}`. A bare `OTEL_TRACE_ID` is missing the parent span id and the sampled flag. Every CLI would become a separate *root* span sharing a trace id: no tree, several roots, and sampling ignored. No SDK reads it; otel-cli models it as an explicit "force" escape hatch. **Recommendation:** use only `TRACEPARENT`/`TRACESTATE`/`BAGGAGE`, and give script authors `<name> traceparent` to mint a valid value for a trace id they choose (`--trace-id`).

### 3.5 Rust API (clap + tracing)

```rust
use clap::Parser;

fn main() -> std::process::ExitCode {
    // Reads env, extracts TRACEPARENT, builds providers only if a destination is set.
    let tel = <name>::init(
        <name>::Config::new(env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"))
            .capture(<name>::Capture::Names) // code-side ceiling (Allowlist arrives in M2)
    );
    // try_parse wrapper: records clap errors/--help as exit 2/0, sets command path + set-flag names.
    let cli: Cli = match tel.parse::<Cli>() { Ok(c) => c, Err(exit) => return exit };

    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer())
        .with(tel.layer())            // Option<impl Layer>: tracing-opentelemetry + log appender; None when off
        .init();

    let code = match run(cli) { Ok(()) => 0, Err(e) => { tracing::error!(error = %e); 1 } };
    tel.finish(code)                  // exit code + status, flush with deadline, returns ExitCode
}
```

- `tel.exit(code) -> !` is for code paths that would otherwise call `std::process::exit`.
- A panic hook (chained with any existing one) records `error.type=panic` and exit code 101, then flushes.
- `Drop` without `finish` records `error.type=unfinished` and flushes. That's best effort; `process::exit` skips it.
- `<name>::propagate(&mut cmd)` / `child_env()`. They take a std `Command`; for tokio's, pass `cmd.as_std_mut()`.
- Cargo features: `clap`, `tracing` and `tls-aws-lc` (default); `tls-ring`, `tls-no-provider`, `metrics` and `grpc` (opt-in). OTLP/HTTP and the spool are always built in. The default build compiles no tonic, h2 or tokio (`cargo tree -e normal -i tonic` finds nothing); they are only *listed* in a consumer's `Cargo.lock`, because Cargo locks every optional dependency whether or not a feature enables it.
- The public API doesn't re-export `opentelemetry` 0.x types beyond `layer()`, so upstream churn stays internal.

### 3.6 Go API (cobra / flag + slog)

```go
func main() {
    ctx, tel := nospan.Start(context.Background(),
        nospan.WithService("tool", version),
        nospan.WithCapture(nospan.CaptureNames)) // code-side ceiling
    defer tel.Recover() // records panic, flushes, re-panics

    err := nospancobra.Execute(ctx, newRootCmd(), tel) // records CommandPath() and the set flags
    tel.Fail(err)                                      // scrubbed status description
    os.Exit(tel.Finish(exitCode(err)))                 // sets attrs, flushes with deadline, returns code
}
```

- For stdlib `flag`: `tel.Flags(flag.CommandLine)` records the set flags through `Visit`.
- `<name>.Inject(ctx, cmd)` handles child processes.
- `tel.Handler(next)` (M2) fans each record out to `next` and to the otelslog bridge, with trace/span ids from ctx.
- `nospancobra.Execute` uses `ExecuteContextC`, so it works even when subcommands define their own persistent hooks.
- Dependency footprint: cobra lives in a **nested module** (`…/<name>/cobra`), so the core module doesn't depend on cobra. The core depends only on otel, sdk, the OTLP HTTP exporters, envcar and otelslog.

### 3.7 Metrics (M2)

- **Default:** no SDK metrics. RED metrics come from spans through the collector's `spanmetrics` connector. That avoids the main pitfall for short-lived processes: every process starts a new cumulative series.
- **Opt-in SDK metrics:** a manual reader collected once at `finish`, with **delta** temporality and no per-process attributes (no pid or instance id).
  - Instruments: `<name>.command.duration` (histogram, s) and `<name>.command.invocations` (counter).
  - Attributes: `process.executable.name`, `<name>.cli.command`, `error.type`.
  - These names live in a library-owned namespace until semconv defines CLI metrics.

### 3.8 ai-workstation integration and trust boundary

What I found: the ai-workstation sandbox (`sandbox.bash`) runs commands under `bwrap --unshare-all` with a cleared environment and explicit `--setenv`. Network is shared only for dev-home/credential runs, and then it's the **host** network namespace. The repo has no OTel today.

**Recommended flow:**
1. For each agent tool call, the host creates a `CLIENT` span: CLI semconv caller span, name = command path or `workstation.run`, with `process.exit.code`. It sits under the agent's turn trace, so every command appears even if it's uninstrumented.
2. The host injects:
   - `TRACEPARENT`/`TRACESTATE` for that span;
   - `<NAME>_SPOOL=/workstation-telemetry`, a **per-run, writable bind mount** of a fresh host directory.

   It injects no `OTEL_EXPORTER_OTLP_*` and no headers or credentials.
3. Instrumented tools inside the sandbox write OTLP request files there. Their children inherit both variables.
4. After the run (or periodically for jobs), the host ingests the directory **as untrusted input**:
   - caps on file count, bytes and spans; the protobuf must decode, otherwise drop it;
   - **overwrites** identity resource attributes with authoritative host values (workspace, task, agent, run id). Claimed values move to an `untrusted.` prefix or are dropped;
   - drops or quarantines spans whose trace id isn't the injected one;
   - forwards over OTLP to the host's collector, which holds all upstream credentials and does fan-out.

**Why not a loopback OTLP endpoint?**
- Most sandboxes have no network.
- Where they do, it's the host netns, so any sandbox (or any local process) could send spans claiming any identity unless each run gets a bearer token. That token would then be a secret in the sandbox env.
- The spool channel ties identity to the directory the host created, needs no secret, and works with or without network.

**Trust boundary:**
- Everything produced inside the sandbox (span names, attributes, logs, even timestamps) is untrusted data.
- UIs must escape it.
- Agents that later read traces must treat it as data, not instructions (prompt-injection surface).
- Only host-stamped attributes are authoritative.
- The flow needs ai-workstation changes (mount, env, ingester). That's a trust-boundary change, so it's operator decision D9.

**Decision M4 D3 (2026-12-31): loopback, no auth, accepted risk.** The ingest collector binds `127.0.0.1:4319` with no token and no unix socket. Sandboxes share the host netns, so a Run can POST to :4319 directly and skip the ingester's identity stamping. The operator accepted that risk. The collector marks what it can: `transform/verify` (`collector/ingest.yaml`) deletes any incoming `workstation.verified`, then sets it to `host-stamped` on resources that carry `workstation.task.id` (the host stamps it on every resource it sends) and to `unverified` on all others. A direct sender that forges `workstation.task.id` can't be told apart from the ingester. The ingester's `untrusted.` move covers claims inside a spool, not direct posts. So `host-stamped` means "claims host identity", not proof.

---

## 4. Repo layout

**Option A (recommended): one monorepo**, native on rz.kjuulh.io and mirrored to github.com/kjuulh/`<name>`:

```
spec/            env resolution table, spool format, attribute list, redaction test vectors (JSON)
rust/            cargo workspace: crates/<name> (lib), crates/<name>-cli (bin)
go/              go.mod  (module <go-path>), cobra/ (nested module)
collector/       forwarder + ai-workstation ingest configs, optional OCB manifest
```

- Shared conformance vectors keep the two implementations honest; one design and one changelog.
- Rust crates go to crates.io (MIT, as in the operator's existing crates). `repository` points at the public GitHub mirror, because rz needs a login to browse.
- Go tags must carry the subdir prefix: `go/v0.1.0`, `go/cobra/v0.1.0`. Rust uses `rust-v0.1.0` or release tooling tags.

**Option B:** separate `<name>-rs` and `<name>-go` repos plus a spec in one of them. Simpler tags, but the vectors and spec drift. Not recommended.

**Go module path (decision D2).** Finding: **rz.kjuulh.io requires login for all access, including git and `?go-get=1`, which returned 404.** So `go get rz.kjuulh.io/...` and proxy.golang.org can't fetch from it. The older git.kjuulh.io (Gitea) did serve `go-import` publicly, and the operator's Go modules have already moved hosts once (`git.front.kjuulh.io/...`). Options:
1. **Vanity path (recommended):** e.g. `go.kjuulh.io/<name>`, served by a static page:
   `<meta name="go-import" content="go.kjuulh.io/<name> git https://github.com/kjuulh/<name> go">`
   - Go ≥1.25 supports the 4th "subdir" field; older clients work through proxy.golang.org.
   - The import path survives a later switch to rz serving it.
   - Needs a small static host and DNS (new infra, so it's the operator's call). If the existing `kjuulh.io` site can serve the meta tag on `/<name>`, the path is `kjuulh.io/<name>` and no new DNS is needed.
2. `github.com/kjuulh/<name>/go`: no infra and works today, but the mirror becomes the permanent identity.
3. `rz.kjuulh.io/kjuulh/<name>`: requires Rhizome to serve anonymous git read and `go-import` for public projects. That's a Rhizome feature and a policy change; it could become the target of option 1's meta later.

---

## 5. Decisions (all accepted as recommended on 2026-12-31)

| # | Decision | Recommendation |
|---|---|---|
| D1 | Name | **`nospan`** (alternatives in §7) |
| D2 | Go module path | Vanity `go.kjuulh.io/<name>` (or `kjuulh.io/<name>` if the site can serve meta) pointing at the GitHub mirror with subdir `go`. Fallback: `github.com/kjuulh/<name>/go` |
| D3 | Repo layout | Single monorepo (Option A) |
| D4 | Spool format | Raw OTLP/HTTP **protobuf request bodies**, one per file; JSONL converter later if `otlpjsonfilereceiver` is wanted |
| D5 | New env settings | Only `<NAME>_SPOOL` and `<NAME>_CAPTURE` (env can only lower capture); everything else standard `OTEL_*` |
| D6 | Zero-config | Export only when a destination is set explicitly (deviates from the spec default `otlp`→localhost) |
| D7 | `OTEL_TRACE_ID` | Don't add it; use `TRACEPARENT`/`TRACESTATE`/`BAGGAGE`, plus `<name> traceparent [--trace-id]` for scripts |
| D8 | Default capture | `names`: command path + set-flag names; no values, no env, no cwd/user |
| D9 | ai-workstation channel | Per-run spool bind mount + host span + host-side ingestion that stamps identity; no OTLP endpoint or credentials in the sandbox |
| D10 | Forwarder / fan-out | Stock OTel Collector (contrib or an OCB build) with our configs; no custom daemon |
| D11 | Companion CLI language | Rust (operator's main language; one binary covering `ship`, `bundle`, `exec`, `traceparent`) |
| D12 | License | MIT (matches existing crates) |

Recorded as design (no decision needed):
- Span name = command path; error.type classes.
- Rust ships its own env carrier until upstream lands one.
- Flush deadline: 2 s default.
- SDK metrics are opt-in with delta temporality.
- 0.x otel types stay out of the public API.

---

## 6. Milestones

- **M1: smallest useful slice (Rust + Go traces, direct OTLP).**
  - `init`/`Start` and `finish`/`Finish`; env resolution (§3.2) with fully-inert zero-config.
  - `TRACEPARENT`/`TRACESTATE` extraction, plus `propagate`/`Inject` for children.
  - One root span with the CLI-semconv attributes, exit code and status.
  - `names` capture level via clap and cobra (and stdlib `flag`); value scrubber on error text.
  - OTLP/HTTP protobuf export with a deadline flush.
  - `spec/` with redaction vectors; tests: golden attributes, zero-config makes no syscalls to the network, flush on exit / panic.
  - Done when a parent → Rust CLI → Go CLI chain shows as one trace in a local collector, and an unset env shows zero overhead.
- **M2: logs + spool.**
  - tracing appender and slog handler bridges with attribute scrubbing.
  - `<NAME>_SPOOL` spool writer (both langs), spill-on-failure, and the `<name>` CLI `ship`/`bundle`/`traceparent`.
  - `allowlist` capture level; opt-in metrics (§3.7).
- **M3: forwarder + fan-out.**
  - `collector/` configs: local forwarder with persistent queues and multi-upstream fan-out, redaction processor, spanmetrics.
  - Optional OCB manifest; docs for CI usage.
- **M4: ai-workstation integration** (in the ai-workstation repo, after D9):
  - host run spans, per-run spool mount + `TRACEPARENT` injection, ingester with identity stamping and caps, forwarding to the host collector.
- **M5: breadth.**
  - `redacted` mode (raw argv with patterns + entropy); `<name> exec`; CI detection (`cicd.*`); gRPC feature.
  - Swap the Rust carrier for upstream's once it lands; track semconv CLI and metrics changes.

---

## 7. Name proposals (checked 2026-12-31)

Checks: crates.io API, pkg.go.dev search, `github.com/kjuulh/<n>` (git ls-remote), the GitHub user/org page, and an rz project search.

| Name | crates.io | pkg.go.dev | kjuulh/<n> on GitHub | GitHub repo/org conflicts | rz | Notes |
|---|---|---|---|---|---|---|
| **nospan** | free | none | free | no org; 7 unrelated tiny repos | free | fits the `no*` family (noil, noworkers, noretry). **Recommended** |
| spanlet | free | none | free | **0 repos**, no org | free | "a little span per invocation"; cleanest namespace |
| cmdspan | free | none | free | 1 unrelated repo, no org | free | most descriptive |
| notrail | free | none | free | GitHub user `notrail` exists; ~10 tiny repos | free | `no*` family; "no trail lost" |
| wakeline | free | none | free | GitHub user `wakeline` exists; `hopsiedev/wakeline` (Rust, 3★) | free | evocative (the wake a command leaves); minor conflict |

Rejected:
- `notrace`: means "do not trace" in Linux kernel ftrace and has 124 GitHub repos.
- `exectrace`: `github.com/coder/exectrace` is a Go module in the same domain.
- `runspan`: there's a `runspan-ai` org.
- `contrail`, `spoor`, `cairn`, `wake`, `crumb`, `tracks`, `tracelet`, `skein`, `plume`: taken on crates.io.

---

## 8. Implementation notes (M1)

- Go module `go.kjuulh.io/nospan` lives in `go/`; the cobra integration is the nested module `go.kjuulh.io/nospan/cobra` in `go/cobra/`.
  - go.kjuulh.io serves `go-import` for `/nospan` (subdir `go`) and `/nospan/cobra` (subdir `go/cobra`), both pointing at the GitHub mirror. The nested module requires the released `go.kjuulh.io/nospan v0.1.0` with no `replace`, so it builds against the tag, and CI fetches it over the network. A change to the cobra module that needs unreleased root changes waits for the next `go/v*` tag (or uses a local, uncommitted `go work`).
- Neither library supports `OTEL_EXPORTER_OTLP_PROTOCOL=grpc` yet. Both always speak OTLP/HTTP protobuf; gRPC is M5.
- `OTEL_PROPAGATORS` isn't read yet. Both libraries always use `tracecontext,baggage`.
- The Rust library resolves the OTLP traces URL itself, using the spec rules: a signal-specific endpoint is used as-is, and a generic one gets `/v1/traces` appended. Headers, compression and TLS settings are still read by `opentelemetry-otlp` from the environment.
- Capture levels in M1: `off` and `names`. `allowlist` and `redacted` arrive in M2 and M5. An unknown `NOSPAN_CAPTURE` value keeps the code's ceiling, because the ceiling is author-approved and env can never raise it.
- The value scrubber matches query keys case-insensitively. That's stricter than semconv, which matches them case-sensitively.
- Rust panic hook: only a panic on the thread that called `init` ends the root span, so panics that are caught on worker threads don't close it early.

---

## 9. Implementation notes (M2, Rust)

- **Spool and spill** follow `spec/spool.md`. The writer is a custom `opentelemetry_http::HttpClient` handed to each OTLP HTTP exporter (`transport/`), so spooled bytes are exactly what the exporter would POST.
  - Spool only: the client writes the body and answers 200, or 507 when the spool is full (the exporter doesn't retry 507). The exporter still needs a URL, so it gets `http://spool.invalid/v1/<signal>`, which is never contacted.
  - Endpoint and spool: the client wraps a blocking reqwest client built the same way `opentelemetry-otlp` builds its default one (on a helper thread, with the export timeout). A network error, 429 or 5xx writes the body to the spool and answers 200, so the exporter's retry loop stops and the spool never holds the same batch twice. A full spool returns the original failure.
  - `reqwest` is named as a direct dependency only to build that client. It's the same version and features `opentelemetry-otlp` already links, so `Cargo.lock` gains no package.
  - The caps are checked by counting every file under the spool before each write. A process writes only a few batches, so the scan is cheap, and it keeps the caps shared between processes that use the same spool.
  - `HttpClient::send_bytes` is written out in the form `#[async_trait]` expands to, so the crate needs no proc-macro dependency.
- **Telemetry is on** when at least one signal has a destination. The tracer provider is then always built, with an exporter only if traces have a destination, so logs and child processes still get trace ids when `OTEL_TRACES_EXPORTER=none`.
- **Quiet by default.** The Rust SDK has no global error handler since 0.28. Its own diagnostics go through `tracing` only with the `internal-logs` feature, which nospan leaves off in every OTel crate. So nothing reaches stderr or the app's `tracing` subscriber.
  - Whenever a signal has a URL, its exporter gets our client (`transport/`), with or without a spool. That client is the one place that sees export outcomes. With `OTEL_LOG_LEVEL=debug` (and only then), it prints network errors, rejected statuses and spool drops to stderr as `nospan: <signal> export: …`, scrubbed, since error text can carry URLs.
  - `Telemetry::dropped()` mirrors Go's `Dropped()`: the batches this process lost because the spool was full or couldn't be written. It's 0 without a spool. Because `finish` consumes the handle, it counts drops up to the moment it's called, which covers batches the processors exported while the tool ran.
- **Not done in Rust, unlike Go:** `opentelemetry-otlp` is built without `gzip-http`, so OTLP bodies are never compressed and spool files need no decompression step. The spill client sets no TLS options beyond reqwest's defaults, which is exactly what `opentelemetry-otlp`'s own default client does. `OTEL_EXPORTER_OTLP_CERTIFICATE` was never honoured in Rust.
- **Sensitive-name rules** (§2.3) live in `names.rs` and are public as `nospan::is_sensitive_name`. The name is normalized (leading `-` dropped, lowercased, `-` and `.` turned into `_`). Most words match anywhere in it, so `author` or `bypass` count as sensitive too: a false positive only hides a value. `sig` must be a whole `_` segment and `key` must end the name, because they'd otherwise match too much (`signal`, `keyboard`). The cases live in `spec/redaction-vectors.json` under `sensitive_names`, next to the scrubber cases, for the Go library to share.
- **Logs** (`tracing` feature): `tel.layer()` adds `opentelemetry-appender-tracing`'s bridge whenever logs have a destination (an OTLP logs URL, or the spool). `OTEL_LOGS_EXPORTER=none` and `OTEL_EXPORTER_OTLP_LOGS_ENDPOINT` follow the same rules as traces.
  - Scrubbing happens at the source: the bridge writes through wrappers of the SDK's `LoggerProvider`/`Logger`/`LogRecord` (`logs/`). `add_attribute` stores `REDACTED` under a sensitive key and scrubs every other string (inside lists and maps too), and `set_body` scrubs the message. The SDK record has no API to rewrite attributes after the fact, and this way no processor, exporter or spool file ever holds the raw value.
  - Trace and span ids come from the SDK: `tracing-opentelemetry` makes the current tracing span the active OTel context, and outside any tracing span the invocation span is active on the `init` thread.
  - `layer()` now returns `Option<impl Layer<S>>`, as §3.5 always said, boxed inside. Composing with `and_then(Option<_>)` doesn't work: a `None` layer's level hint turns the tracing layer off too. The boxed layer needs `S: Send + Sync`, which every subscriber you can install globally already is.
  - `finish` shuts the providers down in parallel, one scoped thread each, so a slow endpoint costs the deadline once rather than once per signal.
- **Allowlist capture** (`Capture::Allowlist`): `Config::allow_flag("env")` marks a flag safe; `Config::force_allow_flag` is the documented-unsafe escape hatch for flags whose names look sensitive. Both take the name with or without leading dashes.
  - As in Go (§10), allowlisting a flag raises the *default* ceiling to `allowlist`, and an explicit `.capture(…)` always wins. `NOSPAN_CAPTURE=allowlist` can't raise a `names` ceiling.
  - clap: only flags set on the command line count, as for flag names; defaults and env-sourced values aren't recorded. Values are read from clap only for flags that will be recorded. One value becomes a string attribute, several a string array, all through the value scrubber.
  - `Telemetry::record_flag_values(flag, values)` gives the same rules to tools that don't use clap.
  - The cases are shared with Go in `spec/redaction-vectors.json` under `allowlist`.
- **Metrics** (feature `metrics`, plus `Config::metrics(true)`; both off by default):
  - The meter provider has one reader: a `ManualReader` (delta temporality) wrapped so that the provider's shutdown at `finish` collects once and exports through the same OTLP exporter setup as the other signals. So OTLP, spool and spill work the same, and no periodic thread runs. `ManualReader` and the `MetricReader` trait need `opentelemetry_sdk`'s `experimental_metrics_custom_reader` feature. They stay internal, so upstream churn there doesn't reach the public API.
  - Exporters are futures even though the blocking client finishes inside them. `block.rs` polls them on the calling thread with a thread-unparking waker, so there's no executor dependency.
  - `nospan.command.duration` measures from `init` to `finish`. Its buckets run from 5 ms to 600 s, the same as Go's (§10), because the SDK defaults are tuned for milliseconds. Attributes are `process.executable.name`, `nospan.cli.command` (only when the command path was recorded, so `Capture::Off` leaves it out, as on the span) and `error.type` (only on failure). There's no pid or instance id, so every run of a command adds to the same series.
  - CI also runs clippy and the tests with `--all-features`, so the metrics code is checked on every push.

---

## 10. Implementation notes (M2, Go)

- **Destinations per signal** (`destination.go`). Traces, logs and metrics each resolve on their own: `OTEL_SDK_DISABLED`, then `OTEL_<SIGNAL>_EXPORTER` (anything but `otlp` turns that signal off), then `OTEL_EXPORTER_OTLP_<SIGNAL>_ENDPOINT` as-is, else the generic endpoint plus `/v1/<signal>`, plus `NOSPAN_SPOOL`. Telemetry is on when traces or logs have a destination, or metrics do and the tool called `WithMetrics()`.
  - As in Rust (§9), the tracer provider is always built when telemetry is on, with an exporter only if traces have a destination. So logs and child processes get span ids even with `OTEL_TRACES_EXPORTER=none`.
- **Spool and spill** follow `spec/spool.md`. One `spoolTransport` (`http.RoundTripper`) per signal goes to `otlp{trace,log,metric}http` through `WithHTTPClient`.
  - Spool only: the body is written and the transport answers 200, or 507 when the spool is full. The exporter URL is `http://spool.invalid/v1/<signal>` and is never dialed.
  - Spill: the transport wraps a clone of `http.DefaultTransport`. A network error, 429 or 5xx writes the body to the spool and answers 200. A full spool returns the original error or response. Other statuses pass through unchanged.
  - Passing our own `http.Client` makes the exporters skip their TLS setup. So the spill transport loads `OTEL_EXPORTER_OTLP_{<SIGNAL>_,}CERTIFICATE`, `CLIENT_CERTIFICATE` and `CLIENT_KEY` itself (`tls.go`). Proxy settings come from `http.DefaultTransport`.
  - `OTEL_EXPORTER_OTLP_COMPRESSION=gzip` is undone before writing, because spool files are uncompressed request bodies.
  - Caps: before each write, every regular file under the spool is counted, down to `failed/<signal>/<file>`, without following symlinks. File names use `crypto/rand` for the 16 hex characters.
  - `Telemetry.Dropped()` returns this process's drop count. The Rust library counts drops too but doesn't expose the count.
  - Export errors (a full spool, an unreachable endpoint without a spool) go to the OTel global error handler. Since M5, nospan's handler counts them and prints them only with `OTEL_LOG_LEVEL=debug` (§13).
- **Flush at `Finish`:** traces, logs and the metrics collection run in parallel under the one flush deadline.
- **slog** (`slog.go`): `tel.Handler(next)` returns `next` itself when logs have no destination. Otherwise it returns a fan-out handler.
  - `next` gets every record untouched. The `otelslog` bridge, on an `sdk/log` batch processor and `otlploghttp`, gets a scrubbed copy. Trace and span ids come from the record's context through the SDK.
  - Level: OTel gets exactly the records `next` accepts. `Enabled` asks `next`, so the app's level is the only knob, and debug logs the app hides don't leave the process.
  - Scrubbing: an attribute whose key matches the sensitive-name rules becomes `REDACTED`. Strings go through `Scrub`. Groups are walked. `Any` values (errors, structs, maps, slices) are formatted to text and scrubbed, since their fields could hold anything. Numbers, booleans, times and durations are kept. The message goes through `Scrub` too (§2.1 principle 4). A group's name isn't checked against the sensitive-name rules, but its values are still scrubbed.
- **Sensitive names** (`sensitive.go`) use the shared rules and vectors from §9 (`spec/redaction-vectors.json`, `sensitive_names`), with the same two regular expressions as `names.rs`. So `--passive` and `--author` count as sensitive. That only hides a value.
- **Allowlist:**
  - `CaptureAllowlist` sits between `names` and `redacted`. `NOSPAN_CAPTURE` accepts `allowlist` and, as always, can only lower the level.
  - `WithAllowFlags(names…)` takes names with or without dashes. When `WithCapture` isn't given, it raises the default ceiling to `CaptureAllowlist`. An explicit `WithCapture` always wins.
  - Sensitive names are dropped silently, so telemetry setup never fails or panics a tool. `ForceAllowFlag(name)` bypasses the check and is documented as unsafe.
  - The values of set, allowlisted flags become `nospan.cli.flag.<name>` (no dashes) through `Scrub`. `tel.Flags` (stdlib) and `nospancobra.Execute` pass all set flags to `Telemetry.RecordFlagValues`, which keeps only allowlisted ones, and only at `CaptureAllowlist`.
- **Metrics** (`metrics.go`): `WithMetrics()` builds a `ManualReader` with delta temporality, collected once at `Finish` and exported through `otlpmetrichttp` (or the spool/spill transport).
  - `nospan.command.duration` is measured from `Start` to `Finish`. Its buckets run from 5 ms to 600 s, because the SDK defaults are tuned for milliseconds.
  - `nospan.command.invocations` is always 1 per process.
  - Attributes: `process.executable.name`, `nospan.cli.command` (only when recorded), and `error.type` (only for a non-zero exit).
  - The meter provider is private, not installed globally.
- **Dependencies added:** `otlploghttp` v0.24.0, `otlpmetrichttp` v1.48.0, `sdk/log`, `sdk/metric` v1.48.0 and `contrib/bridges/otelslog` v0.21.1. Through them comes `go.opentelemetry.io/proto/slim/otlp`, an OTel module. Nothing outside OpenTelemetry was added.
  - **Binary size (M5):** the OTLP/gRPC exporters (`otlptracegrpc`, `otlploggrpc` v0.24.0, `otlpmetricgrpc`, all OTel modules; `google.golang.org/grpc` v1.85.0 was already in the graph through `proto/otlp`) add about 1.05 MB to `examples/demo` (25.6 → 26.6 MB; stripped 17.0 → 17.7 MB, +4%). Building with `-tags nospan_nogrpc` leaves them out; the stripped binary is then exactly as large as before M5.

---

## 11. Implementation notes (M3)

- **Component names follow v0.167.0.** That release renamed components to snake_case: `otlp_http`, `span_metrics`, `resource_detection`. The old names (§1.7, §3.3) are deprecated aliases that log a warning, so the configs use the new ones.
- **No `batch` processor.** It is deprecated in v0.167.0. Each `otlp_http` exporter batches in `sending_queue.batch` (flush 1 s, 512–4096 items), behind its own `file_storage` persistent queue: 5000 requests, retry with no elapsed-time cap.
- **Composition by `--config` merging.** Lists replace rather than append; the append gate `confmap.enableMergeAppendOption` is alpha and won't stabilize as is. So the forwarder routes each signal `<signal>/in` → `forward` connector → `<signal>/out`, and fragments add pipelines on the hub:
  - `spanmetrics.yaml` and `archive.yaml` only add pipelines.
  - `redaction.yaml` restates the three `*/in` processor lists.
  - `ingest.yaml` names `redaction` in those lists too, so it fails validation without `redaction.yaml`.
  - An overlay can't delete a map key, so `forwarder.yaml` holds only upstream A with no auth header. `upstream-a-auth.yaml` adds the header; `upstream-b.yaml` adds exporter B and restates the three `*/out` exporter lists (no other fragment may restate them later).
- **Example env names.** `UPSTREAM_{A,B}_{ENDPOINT,AUTHORIZATION}`, `FORWARDER_STATE_DIR`, `FORWARDER_ARCHIVE_DIR` and `INGEST_STATE_DIR` are placeholders in example collector configs that users edit. They are not library settings, so they don't use the `NOSPAN_` prefix (D5). An unset `*_AUTHORIZATION` in a fragment that uses it sends an empty header.
- **Collector redaction** (`redaction.yaml`):
  - masks with `REDACTED` (§1.5) and keeps every key (`allow_all_keys`);
  - `summary: silent`, because masked-key lists can leak; use `debug` while tuning;
  - sensitive names use `blocked_key_patterns` matched per key segment; token shapes, URL userinfo, secret query parameters, `--name=value` and `NAME=value` use `blocked_values`.
  - Limits: the processor never sees resource attributes, span names or status messages. A masked array becomes its JSON string. There's no entropy heuristic, and `--name value` pairs aren't caught. The patterns were checked by sending a span through the composed collector.
- **span_metrics:**
  - only spans that carry `nospan.cli.command` are counted, via `filter/cli_spans`; child spans still reach upstreams;
  - cumulative by default, because the collector holds the state, so short CLIs don't churn series; delta is documented as the alternative;
  - unit `s`, a cardinality limit of 2000, and `collector.instance.id` kept for the single-writer principle.
- **Ingest** (M4 target): loopback `:4319`, its own state directory, and internal metrics on `:8889`, so it can run beside a forwarder. Per-client auth (`bearertokenauth`) would mean a new secret; M4 D3 decided against it (§3.8: no auth, accepted risk, `transform/verify` marks resources `host-stamped` when they carry `workstation.task.id`, else `unverified`). Both values are strings, so the attribute has one type in backends.
- **Stability (v0.167.0).**
  - Stable: `otlp` receiver, `otlp_http` exporter.
  - Beta: `memory_limiter`, `resource_detection`, `file_storage`, `forward`, `redaction` (traces).
  - Alpha: `redaction` for logs and metrics, `span_metrics`, `filter`, `file`.
- **Validation.**
  - `collector/validate.sh` runs `otelcol-contrib validate` on 7 combinations plus one expected failure, and downloads nothing. The CI step waits on the operator's approval of the collector binary as a CI dependency.
  - The OCB manifest was built once locally; the resulting `otelcol-nospan` passes the same script.

---

## 12. Implementation notes (CLI)

- Crate `rust/crates/nospan-cli`, binary `nospan`. A library half (`nospan_cli`) holds the commands so `tests/` can call them directly; `main.rs` only parses and dispatches.
- **Dogfooding:** the CLI calls `nospan::init` and `tel.parse()`, so it's inert unless an OTLP destination is set. Then it exports one span per run (command path + set-flag names, as with any nospan tool). It depends on the library with only the `clap` feature.
- **Dependencies:** clap (derive), the nospan library, and `reqwest` (`blocking` + `rustls`, approved; the same build already in the lockfile through opentelemetry-otlp). The operator declined `tar` and `zstd`: bundles are an uncompressed record format of our own (`spec/spool.md`), written with std only.
- **`nospan traceparent`** prints `00-<trace>-<span>-<flags>`.
  - `--trace-id` must be 32 hex characters and not all zero. Uppercase is accepted and lowercased. Bad input exits 2.
  - Without `--trace-id`, a valid incoming `TRACEPARENT` donates its trace id **and its sampled flag**, so a script step stays in the same trace and keeps the upstream sampling decision. An invalid incoming value is ignored, and a new trace starts. `--sampled`/`--not-sampled` always win; with no parent the default is sampled.
  - The span id is always fresh. It's a new parent id for the step, not the CLI's own (short-lived) span.
  - Incoming values are parsed per W3C: lowercase only; version `ff` is invalid; `00` has exactly four fields; later versions may append `-…`.
  - Random ids come from `/dev/urandom`. Where that doesn't exist, std's OS-seeded `RandomState` keys are the fallback. No new crate.
- **Spool walking** follows `spec/spool.md`: only regular `*.pb` files in `<dir>/{traces,logs,metrics}/` are listed, sorted by name (the `<unix_nanos>` prefix makes that oldest first). `.tmp`, other names, symlinks, subdirectories, unknown signal directories and `failed/` are skipped. A missing directory is empty. `ship` doesn't delete stale `.tmp` leftovers yet; the spec allows it after one hour.
- **`nospan ship <dir|bundle> [--endpoint URL] [--failed-out FILE]`:** a regular file is replayed as a bundle (rules in `spec/spool.md`: validated first, never modified, undelivered records go to `--failed-out`); anything else is treated as a spool directory. `--failed-out` with a directory is a usage error (exit 2), because a spool already keeps undelivered files in place. For directories:
  - `--endpoint` is a base URL, and `/v1/<signal>` is appended. Without it, the OTLP env rules apply: `OTEL_EXPORTER_OTLP_<SIGNAL>_ENDPOINT` as-is, else `OTEL_EXPORTER_OTLP_ENDPOINT` + `/v1/<signal>`.
  - Headers come from `OTEL_EXPORTER_OTLP_<SIGNAL>_HEADERS`, else `OTEL_EXPORTER_OTLP_HEADERS`. The signal-specific variable replaces the generic one; they aren't merged. Values are percent-decoded. The timeout comes from `OTEL_EXPORTER_OTLP_{<SIGNAL>_,}TIMEOUT` (default 10 s).
  - Bodies are sent as-is with `Content-Type: application/x-protobuf`.
  - 2xx deletes the file. 429, 5xx, a network error, or an unexpected 1xx/3xx keeps it. Any other 4xx moves it to `<dir>/failed/<signal>/<name>`, keeping the signal for inspection or replay.
  - Redirects aren't followed, so headers (credentials) only go to the configured host. Error messages don't include URLs.
  - The run **stops at the first retryable error** and keeps the remaining files: the endpoint is unlikely to take the next one, and an unreachable endpoint would otherwise cost one timeout per file.
  - Files are listed once at the start, so spans that the CLI itself writes to a spool while shipping it are left for the next run.
  - Exit codes: 0 when everything was delivered; 1 when files or records were kept or rejected; 2 for usage, config or input errors (no endpoint for a signal that has data, a malformed bundle, `--failed-out` misuse).
- **`nospan bundle <dir> -o FILE [--remove]`** writes the finished spool files as one bundle (`spec/spool.md`): `<FILE>.tmp` created exclusively with mode 0600, synced, then renamed. `-o` is required, so there's no default name. `--remove` deletes the source files only after the rename. A pre-existing `.tmp` fails the run and is left alone.
  - Readers stream records and check each header before allocating, so a forged 64 MiB length on a small file costs nothing. The cap matches the spool's total-bytes cap.
- **`nospan exec [--capture LEVEL] -- <cmd> [args…]`** wraps an uninstrumented command (prior art: `otel-cli exec`, §1.5).
  - **Spans.** nospan's own invocation span (`nospan exec`, `INTERNAL`, as for every subcommand) is the parent of one `CLIENT` span for the wrapped command, the CLI semconv's caller span, made with the library's `Telemetry::start_command` (§14). Its name and `process.executable.name` are the program's base name, never arguments, so the name stays low-cardinality. The child gets `TRACEPARENT`/`TRACESTATE`/`BAGGAGE` for the `CLIENT` span, so an instrumented child's own span nests under it. The rest of the env is inherited.
  - **Attributes:** `process.executable.name`, `process.pid` (the child's), `process.args_count` (at `names` and above), `process.exit.code`, and, when the code isn't 0, `error.type` and status Error. `error.type` is `exit_<n>`, `signal_<n>`, `not_found`, `permission_denied` or `spawn_failed`. nospan's own span ends with the same exit code and `error.type`.
  - **Capture.** `--capture off|names|redacted` (default `names`) is the code ceiling for the wrapped command, and `NOSPAN_CAPTURE` can only lower it. At `names` an uninstrumented command records only its executable name and argument count. `redacted` adds `process.command_args` through the library's argv redaction (§2.3). `allowlist` isn't offered: nospan doesn't know the flags of a command it doesn't instrument. nospan's own span records only that `--capture` was set, not its value.
  - **Exit codes, as in a shell:** the child's code; 128+n when signal n killed it; 127 when the command isn't found; 126 when it can't be run (permission denied or another spawn error); 1 when waiting for it fails; 2 for usage errors. The span is flushed with the normal deadline (`finish`) before exiting.
  - **Signals:**
    - `SIGINT` relies on process-group semantics. A terminal's Ctrl-C already reaches the child, which stays in nospan's foreground process group (so it can still read the terminal). Re-sending it would deliver a second `SIGINT`, which tools such as terraform treat as "abort now". nospan's handler does nothing, so nospan outlives the child and flushes. A `SIGINT` sent with `kill` to nospan's pid alone doesn't reach the child.
    - `SIGTERM` is forwarded. Supervisors (`docker stop`, CI cancellation, `kill`) usually signal one pid, so without forwarding the child would be orphaned. nospan then exits 143 after the child does.
    - Other signals keep their defaults. Handlers, unlike ignored dispositions, reset at `exec`, so the child starts with ordinary signal handling.
    - std has no signal API, so the CLI names `libc` (unix only) for `sigaction` and `kill`. It's already in the lockfile, so `Cargo.lock` gains no package. On non-unix targets there's no forwarding.
  - **Inert** without config: the child still runs, there's no span, and an incoming `TRACEPARENT` reaches the child untouched.
  - Not done: otel-cli's `{{traceparent}}` argument templating and `--tp-carrier` file. Children read `TRACEPARENT` from the env.
- CI: `cargo test --workspace` and clippy already cover the CLI crate, so no CI change was needed.

---

## 13. Implementation notes (M5, Go)

- **Quiet errors** (`errors.go`). When telemetry is on, `Start` installs an OTel global error handler that counts errors instead of printing them; the SDK's default handler wrote every failed export to the CLI's stderr. `OTEL_LOG_LEVEL=debug` (case-insensitive, the standard variable) also prints each one as `nospan: otel: <message>`, scrubbed, since error text can carry URLs. `Telemetry.ExportErrors()` returns the count; `Dropped()` is unchanged. Failed metric collection and export at `Finish` go through the same handler. The handler is process-global and stays installed after `Finish`. When telemetry is off nothing is installed.
- **`redacted` capture** (`argv.go`, `argv_flag.go`, `entropy.go`, `command_args.go`).
  - `CaptureRedacted` sits above `CaptureAllowlist`. Only the code can set it (`WithCapture(CaptureRedacted)`); `NOSPAN_CAPTURE=redacted` never raises a lower ceiling. It records `process.command_args` (string array, semconv) from `os.Args` at `Finish`, and everything `allowlist` records.
  - The rules and their order are specified in `spec/redaction-vectors.json` under the new `argv` key, so the Rust library implements the same thing. The format is backward compatible: a new top-level object with its own `description` and `cases` (`args`, optional `sensitive_shorts`, `expected`); an array inside `args` is joined, like `input_parts`.
  - A sensitive flag's value is redacted after `=`, or as the whole next argument (even if it looks like a flag: Go's `flag` and pflag both take it as the value). Flags are recognised after `--` too, because `nospan exec -- curl --token x` is exactly where secrets show up. Arguments that only look like flags (`-----BEGIN …`) are treated as values.
  - Short flags: `Telemetry.ShortFlags(map[short]long)` tells the redactor which shorts stand for sensitive long names. `nospancobra.Execute` passes every shorthand of the command that ran, inherited ones included; the core keeps only those whose long name is sensitive. In a single-dash group the first sensitive short hides the rest of the argument or the next one (`-vp x`, `-pX`, `-p=X`). The stdlib `flag` package has no shorts.
  - `NAME=value` arguments (env assignments, `--set db.password=x`) use the sensitive-name rules, which are broader than the scrubber's assignment pattern. Then the value scrubber runs, then the entropy heuristic.
  - **Entropy heuristic:** a run of 32+ hex characters with Shannon entropy ≥ 3.0 bits/char, or a run of 32+ `[A-Za-z0-9+/_-]` characters that mixes upper case, lower case and digits with entropy ≥ 4.0 bits/char, becomes `REDACTED`. Thresholds were picked from 20,000 random samples per shape: 32-char random hex has p0.1 = 3.10 and 32-char random base64 has p0.1 = 4.10, so fewer than 0.1% of random secrets slip through. Identifiers, kebab-case names, paths and UUIDs stay below the threshold or lack the mixed classes. Known false positives: commit SHAs and digests (hex) and long CamelCase names that contain digits. They are hidden, which is the safe side; the mode is documented as best-effort.
- **CI detection** (`cicd.go`, `cicd_table.go`, `spec/cicd.md`).
  - Runs only when telemetry is on: a few `getenv` calls, then the root span gets `cicd.*` and `vcs.*` attributes (semconv registry, release candidate). They go on the root span, not the resource, so opt-in metrics keep their low cardinality and child spans don't repeat them.
  - Providers: GitHub Actions, GitLab CI, Woodpecker, Buildkite and a generic `CI=true|1`. `nospan.ci.provider` names the provider, because semconv has no attribute for the CI system; a generic CI gets only that attribute.
  - The mapping is data: `spec/cicd.md` holds the tables (templates with `${VAR}` and `else` fallbacks), and `cicd_table.go` holds the same table as text, parsed on first use. `TestCICDTableMatchesSpec` parses the Markdown and fails if the two differ.
  - Only identifiers and web URLs are mapped. Clone URLs and token variables are never read (GitLab's `CI_REPOSITORY_URL` embeds the job token), and every value goes through `Scrub` anyway.
- **gRPC** (`protocol.go`, `grpc.go`, `grpc_off.go`).
  - `OTEL_EXPORTER_OTLP_<SIGNAL>_PROTOCOL`, else `OTEL_EXPORTER_OTLP_PROTOCOL`, set to `grpc` switches that signal's **direct** export to `otlp{trace,log,metric}grpc`. Anything else, including `http/json`, keeps OTLP/HTTP protobuf.
  - With gRPC, nospan passes only the timeout and the deadline-bounded retry. The exporter reads the endpoint (used as-is, no `/v1/<signal>`), TLS files, `OTEL_EXPORTER_OTLP_INSECURE`, headers and compression from the standard env itself.
  - **Spool and spill stay OTLP/HTTP**, because spool files are HTTP request bodies. Spool-only always uses the HTTP body writer, whatever the protocol. With an endpoint, a spool and `grpc`, the signal exports over gRPC with **no spill**: there is no HTTP round trip to divert, and re-encoding failed batches would mean custom serialization (§3.3). Failed gRPC exports are counted in `ExportErrors()`. Use `http/protobuf` (the default) where spill matters.
  - The build tag `nospan_nogrpc` leaves the gRPC exporters out (`grpc_off.go`); the protocol variables are then ignored and every signal speaks OTLP/HTTP. CI vets and tests both builds. Zero-config stays inert in both: one goroutine before and after `Start`, no sockets. Binary size: §10.
- **Codebench:** the new modules keep CC ≤ 6 and functions ≤ 15 lines. `telemetry.go` and `metrics.go` were split (`status.go`, `metrics_instruments.go`) so the file-size p90 didn't grow.

---

## 14. Implementation notes (M5, Rust)

- **Redacted capture** (`Capture::Redacted`, `NOSPAN_CAPTURE=redacted`): above `allowlist`, so allowlisted values are still recorded. It's never a default; only `Config::capture(Capture::Redacted)` allows it, and env can only lower it.
  - At `finish` (or a panic) the whole process argv (`std::env::args_os`, argv[0] included, as semconv does) becomes `process.command_args`. It's set at the end, as in Go, so the clap integration has named its short flags by then.
  - The rules (`redact/`) are exactly the ones in the `argv` section of `spec/redaction-vectors.json`, written by the Go worker; Rust passes every case unchanged. In short: a sensitive `--name=value` loses the value; a bare sensitive `--name` hides the **next argument whatever it is**; `--` changes nothing; a sensitive `NAME=value` (dots allowed, so `helm --set db.password=x` works) loses the value; everything else goes through the value scrubber, then the entropy heuristic.
  - **Short flags:** `Telemetry::short_flags(&[('p', "password")])` marks shorts whose long name is sensitive, so `-p x`, `-px`, `-p=x` and groups like `-vp x` are hidden. `parse()` passes every short and short alias of the commands on the path. Raw argv alone has no such mapping, so `start_command` uses none.
  - **Entropy:** runs of 32+ hex characters with Shannon entropy ≥ 3.0 bits/byte, then runs of 32+ `[A-Za-z0-9+/_-]` that mix upper case, lower case and digits with entropy ≥ 4.0, become `REDACTED`. That catches 40-hex git SHAs too; hiding them is the accepted false positive. UUIDs, paths and long identifiers stay.
- **Wrapped commands** (`nospan exec`): `Telemetry::start_command(program, args, ceiling) -> CommandSpan` starts a CLIENT child of the invocation span, so the wrapper's own span stays the root of its work. Its level is `ceiling` lowered by `NOSPAN_CAPTURE`, independent of the wrapper's `Config` ceiling, because the wrapper decides per command.
  - Name and `process.executable.name` are the program's base name. `process.executable.path` is set only when the program was given as a path (`./x`, `/bin/x`), since a bare name would need a `PATH` lookup. `process.args_count` (argv[0] included) from `names`; `process.command_args` (`[program, args…]`, redacted) only at `redacted`.
  - `CommandSpan::propagate(&mut Command)` injects this span's context, `set_pid` records `process.pid`, and `end(code, error_type)` marks it like the invocation span (`exit_<n>` by default; the caller passes `signal_<n>` for a signal). Drop without `end` gives `error.type=unfinished`. Everything is a no-op when telemetry is off.
- **gRPC** (cargo feature `grpc`, off by default; `pipeline/grpc.rs`, `pipeline/otlp/`). Same behaviour as Go (§13):
  - `OTEL_EXPORTER_OTLP_<SIGNAL>_PROTOCOL`, else `OTEL_EXPORTER_OTLP_PROTOCOL`, set to `grpc` (any case) switches that signal's **direct** export to opentelemetry-otlp's `grpc-tonic` exporter. The endpoint is used as-is: a generic endpoint gets no `/v1/<signal>`. Anything else, `http/json` included, stays OTLP/HTTP protobuf.
  - **Spool and spill stay HTTP.** Spool-only always uses the HTTP body writer, whatever the protocol. With an endpoint, a spool and `grpc`, the signal exports over gRPC with **no spill**, as in Go: tonic has no client hook to divert a failed body, and re-encoding batches would be custom serialization (§3.3). Use `http/protobuf` (the default) where spill matters. Failed gRPC exports are quiet: with `internal-logs` off, not even `OTEL_LOG_LEVEL=debug` shows them.
  - **Runtime:** tonic's channels need tokio. When a signal uses gRPC, nospan starts one current-thread runtime, driven by a parked helper thread (`nospan-grpc`), and builds the gRPC exporters inside it. The SDK's batch threads then export through those channels from outside any runtime. This works whether or not the tool runs its own tokio runtime (tested). Without a gRPC signal no runtime or thread exists, so zero-config stays inert.
  - Headers come from `OTEL_EXPORTER_OTLP_{<SIGNAL>_,}HEADERS`, read by the exporter from the process env, as for HTTP. `https://` endpoints get TLS with the platform's roots (`tls-aws-lc` + `tls-roots`, the same aws-lc-rs and rustls-native-certs that reqwest already links). `gzip-tonic` is left off, like `gzip-http`.
  - **Without the feature**, `grpc` falls back to http/protobuf, with the generic endpoint getting `/v1/<signal>` as usual. With `OTEL_LOG_LEVEL=debug`, a one-line note goes to stderr, and only when telemetry is on.
  - **Cost:** the feature adds 17 crates to the build: tonic, tonic-prost, tonic-types, h2, hyper-timeout, tokio-util, tokio-stream, indexmap, hashbrown, equivalent, fnv, base64, pin-project and prost-types, plus the proc-macros pin-project-internal, tokio-macros and tracing-attributes. All of them come through `opentelemetry-otlp/grpc-tonic`; tokio is named directly only to start the runtime, with features (`rt`, `net`, `time`) the graph already enables. Release `examples/demo`, stripped, on x86_64 Linux grows from 8.29 MiB to 9.70 MiB (+1.41 MiB, +17%). The default build is unchanged.
  - Tests: an h2c test collector (`tests/support/grpc.rs`, on h2 and tokio, both already in the graph through tonic) decodes the gRPC `Export` calls. CI runs it through the existing `--all-features` clippy and test steps, plus a `--no-default-features --features grpc` build.
- **CI detection** (`cicd/`): implements `spec/cicd.md` like Go (§13). Attributes go on the root span (`cicd.*`, `vcs.*` and `nospan.ci.provider`), only when telemetry is on, since `root::start` is the only caller. Every value goes through the scrubber.
  - The table is data: `cicd/table.rs` holds the same compact text as Go's `cicd_table.go`, parsed once on first use. A unit test reads `spec/cicd.md` with the same rules as Go's `TestCICDTableMatchesSpec` and fails if they differ. So the spec, Go and Rust can't drift apart silently.
  - Detection values are trimmed and compared case-insensitively. A template applies only if all its `${VAR}`s are set and non-empty after trimming, the same rule `settings::get` already uses.


---

## 15. Operator confirmations (2027-01-01)

- **Direct dependencies** approved: `libc` (CLI, unix only), `tokio` (optional, only the `grpc` runtime), `h2` (dev, the gRPC test collector) and `reqwest` (the library's spill client). None added a package to `Cargo.lock`.
- **Quiet errors** by default: export errors are counted, and printed to stderr only at `OTEL_LOG_LEVEL=debug` (Go §13, Rust §9).
- The `opentelemetry_sdk` feature **`experimental_metrics_custom_reader`** is accepted. Its types stay internal (§9).
- **Codebench:** rises in history metrics (churn, PR-units and similar) are accepted as inherent to new code. Structural metrics (complexity, function and file size, duplication, cycles) must still not worsen.
- **Collector CI image:** `docker.io/otel/opentelemetry-collector-contrib:0.167.0`. It's built from scratch (only `/otelcol-contrib`, CA certificates and a default config) and has no shell, so the `collector` CI step runs in the Go step's Debian image: `collector/fetch-otelcol.sh` pulls the image's binary layer by digest, checks its sha256, and `collector/validate.sh` runs against it. The step validates only and deploys nothing.
- **crates.io publishing** is deferred; nothing is published now.
- **Go release tags** (`go/v0.1.0`, `go/cobra/v0.1.0`, §4) are approved.
- **Commit size:** every commit touches at most 10 files.
- **GitHub mirror:** `kjuulh/nospan` mirror 1 to `github.com` `kjuulh/nospan` syncs trunk and forwards new tags after the branch syncs (it never overwrites). Its first tag forward, `go/v0.1.0`, reached GitHub within seconds.
- **Go releases:** `go/v0.1.0` is tagged at `6bbfbea` and `go/cobra/v0.1.0` at the commit that drops the cobra `replace`. Tags are immutable: a mistake is fixed by a new version, never by moving or deleting a tag.

---

## 16. Exit latency with an unreachable collector (2027-01-01)

Goal: telemetry must never slow or break a command. Before this change, `finish` could wait up to the whole flush deadline (`OTEL_EXPORTER_OTLP_TIMEOUT`, default 2 s) whenever the collector was down, and both exporters retried within it.

**Approach, following prior art.** HTTP clients separate the connect budget from the request timeout: curl's `--connect-timeout`, reqwest's `connect_timeout`, Go's `net.Dialer.Timeout` next to the request deadline. The OTel spec's retry guidance is meant for long-lived processes. A CLI exits right after one attempt, and its durability comes from the spool (§3.3, spill), not retries. So:

- **Connect budget: 100 ms**, a fixed constant, not a setting. It covers name resolution and TCP connect, and in Rust the TLS handshake too (reqwest's connect timeout wraps the whole connector); Go bounds the handshake with its own 100 ms. It's separate from the request timeout, so a reachable collector that is slow to answer still gets the whole flush deadline. 100 ms is generous for the recommended setups (a forwarder on loopback, §3.3c, or a LAN/tailnet collector: 3–10 ms measured) and covers a TLS handshake to a nearby remote endpoint (about 60 ms measured).
- **One attempt, no retries.** The SDK exporters' retry policies are disabled (Rust `RetryPolicy::disabled()`, Go `RetryConfig{Enabled: false}`), over HTTP and gRPC.
- **Spill.** With `NOSPAN_SPOOL` set, a batch that fails to connect goes to the spool straight away (spec/spool.md), so the data isn't lost and the tool isn't slowed.
- **Always our client.** Whenever a signal has an OTLP/HTTP URL, the exporter sends through nospan's own client, with or without a spool, so the connect budget always applies.
- **Slow 200** (collector accepts the connection and answers late) is still bounded by the flush deadline. Lower `OTEL_EXPORTER_OTLP_TIMEOUT` if that matters. Spilling a request that is already in flight could duplicate data.
- **gRPC.** Go bounds each connection attempt (TCP, TLS and the HTTP/2 preface together) at 200 ms through `grpc.WithConnectParams` (`connect.go`, `grpc.go`). A custom dialer would have switched off grpc-go's `HTTPS_PROXY` support, and 100 ms for the whole attempt was flaky on loopback under `-race`. gRPC's own DNS lookup is bounded only by the request deadline. Rust's exporter builds its own lazy tonic channel, so Rust gets no separate connect budget: an unreachable gRPC endpoint costs up to the flush deadline, but without retries. Use OTLP/HTTP (the default) where exit latency matters.
- **Risk:** with retries off, a distant collector whose TCP and TLS round trips exceed 100 ms fails on its single attempt, and the batch is lost unless a spool is set. Point CLIs at a nearby forwarder (§3.3c) in that case.
- **Go files:** `connect.go` holds `connectTimeout` and the network transport (a clone of `http.DefaultTransport`, so proxy settings still apply, plus the TLS files from the env); `tls.go` keeps only the TLS env loading.

**Measured** (release `examples/demo`, exit time, Linux, 2027-01-01):

| Case | Rust before | Rust after | Go before | Go after |
|---|---|---|---|---|
| no config | 1 ms | 1 ms | 3 ms | 3 ms |
| collector answers | 5 ms | 6 ms | 4 ms | 4 ms |
| connection refused | 885 ms | 5 ms | 1610 ms | 4 ms |
| blackholed IP (10.255.255.1) | 2006 ms | 106 ms | 2006 ms | 104 ms |
| name doesn't resolve (NXDOMAIN) | 9 ms* | 10 ms | 10 ms* | 7 ms |
| slow 200 (answers after 10 s) | 2005 ms | 2005 ms | 2007 ms | 2004 ms |

\* The NXDOMAIN answer itself is fast. Before the change the cost came from the retries, and depended on the resolver. A resolver that never answers (off-network) is bounded by the connect budget: tested in Rust with a hanging resolver (`transport/tests/network.rs`); Go's dialer deadline covers the lookup too.

**Inside a tool's tokio runtime.** Consumers such as grund and rhizome are tokio apps, and nospan uses blocking reqwest, which panics if built or driven from a runtime thread. It never is: the client is built on a helper thread (`transport/network.rs`), exports run on the SDK's batch threads, and `finish` flushes on scoped threads of its own (`Pipelines::shutdown`). `tests/runtime.rs` runs init, `parse_from` and `finish` on a multi-thread runtime, on one of its workers and on a current-thread runtime, against a live collector, a refused endpoint, a refused endpoint with a spool, and an invalid endpoint (whose client is dropped on the runtime thread). None panic. `finish` does block the calling worker for up to the flush deadline, which is fine at exit.

---

## 17. Dogfooding intake (2027-01-01)

Gaps reported by the workers integrating nospan in grund, forest, dutop, rz, keystone, fleet and workstation-cli, with what was done about each.

- **`global = true` clap flags** (grund, rz, keystone): a global arg appears in the matches of every level, so the flag was recorded once per level, and clap's debug assertions panicked when `value_source` was asked about a subcommand's global id at its parent. `collect_flags` now looks the arg up on the level's own `Command` before asking, and records each flag name once.
- **`Telemetry::record_matches(&Command, &ArgMatches)`** (grund): the recording `parse_from` does, for tools that match with their own `Command`, retry the parse or print usage errors themselves. `parse_from` calls it too. A later call records again; the span keeps the last path and flags.
- **Process-wide ending** (forest, grund): the handle can't reach deep `std::process::exit` calls or an `exec` handoff. `init` now also registers the invocation process-wide (`live.rs`, replaced by a later `init`), and three free functions use it: `nospan::end(code)` ends and flushes without exiting (a later `finish` does nothing more), `nospan::exit(code) -> !`, and, on unix, `nospan::exec(&mut Command) -> io::Error`. `exec` propagates the current context to the command, ends the span with `nospan.cli.exec` set to the program's base name and no exit code or error (the process lives on as the program), flushes, then `exec`s, and returns only the `exec` error. All are no-ops when telemetry is off. Before ending the span, `exec` resolves the program the way execvp does (a path containing `/` is used as given, from the command's working directory; a bare name is searched on the command's `PATH`, else the process's) and checks it is an executable file (`runnable.rs`). If not, it returns `NotFound`/`PermissionDenied` with the span still open, so a failed handover is reported by the tool (`exit(code)`, `fail`) instead of exported as a finished exec (grund). An `exec` that still fails after the check (a race, or a bad interpreter line) is the accepted remainder: its span already says exec'd.
- **Current context** (forest, rz, fleet): `propagate`, `child_env`, `Telemetry::start_command` and the new free `nospan::start_command` use the current `tracing` span's context, else the thread's active OTel context, else the invocation span. Work on threads `init` never saw, such as tokio workers, still joins the invocation trace, and command spans nest under the `tracing` span that runs them.
- **`fail_as`** (dutop) isn't needed: `set_error_type(class)` plus `fail(message)` already set both.
- **`OTEL_TRACES_EXPORTER=console`** (rz): documented as unsupported rather than implemented. A console exporter would mean a new dependency (`opentelemetry-stdout`), and `OTEL_LOG_LEVEL=debug` already covers debugging exports.
- **Flush on SIGINT/SIGTERM** (fleet, approved by the orchestrator 2027-01-01): a library must not take signals by default, so this is opt-in and unix-only. `nospan::flush_on_signals()` takes SIGINT, SIGTERM and SIGHUP, but only those still at their default disposition, so a tool's own handler or `SIG_IGN` wins. The handler only writes the signal number to a non-blocking close-on-exec pipe (the self-pipe pattern), and a `nospan-signals` thread ends the span and flushes within the usual deadline. `nospan::exit_by_signal(sig) -> !` is the same ending for tools with their own handling (e.g. after `tokio::signal::ctrl_c().await`). Both then restore the signal's default disposition and re-raise it, so the process dies by the signal as it would have without nospan, and the shell's `$?` is unchanged. A second signal during the flush kills the process at once. The span gets `process.exit.code = 128 + sig` (the shell's convention, what the user sees in `$?`) and `error.type = signal_<n>`. Nothing is installed when telemetry is off. `libc` became a direct unix dependency for this; it adds no code, since every consumer already links it through std, tokio and reqwest. Go parity (`signal.Notify`) is still open.
- **Failure messages** (dutop, forest, grund): `fail` stores the raw message, which is cleaned once at finish, when the command path and allowlisted values are known. Three steps, the same in Rust and Go, with cases in `spec/redaction-vectors.json` (`cases`, `echoed_args`, `home_dir`). (1) This process's own command-line values found in the message (positionals, and the text after `=` in a flag) become `REDACTED`. Errors often echo a path or name the user typed, which nospan never records by default. Words of the recorded path, recorded allowlisted values and values under 4 characters are kept, so messages aren't mangled. A value joined to a short flag (`-ofile`) is not caught. (2) The process's home directory becomes `~`. (3) The usual scrubber runs, and it now also turns any `/home/<name>` or `/Users/<name>` into `/home/USER` or `/Users/USER` everywhere, logs and attributes included, because user names are personal data. A sensitive word after `/` and followed by `:` is a file path (`read /tmp/x-secret: …`), not an assignment. Other absolute paths (`/tmp`, `/var`, `/etc`) are kept unless they were command-line values.
- **Span attributes are scrubbed** (grund, forest): `tel.layer()` exported `tracing` fields verbatim. A `Scrubbing` wrapper around the batch span processor now applies the log-record rule to each ended span before the batch processor, exporter, spool or spill sees it. It covers the span name, attributes, event names and attributes, link attributes and the error description. Values under sensitive names become `REDACTED`, and every other string (arrays too) goes through `scrub()`. nospan's own spans (scope `nospan`) skip only the sensitive-name check: they already follow the capture rules, and `force_allow_flag` is deliberate.
- **Root spans on tokio workers** (forest): tracing-opentelemetry parents a root span on the thread-local `Context::current()`, which is only set on the `init` thread. `tel.layer()` now puts `Attach`/`Detach` layers around it. While a contextual span or event is created, they attach the current context, or the invocation context if no OTel span is active. So root spans on any thread join the invocation trace. Spans with a parent, and explicit roots (`parent: None`), behave as in tracing.
- **TLS provider is a cargo feature** (fleet, grund): `tls-aws-lc` (default), `tls-ring`, `tls-no-provider`. A ring-only build has no aws-lc-rs or aws-lc-sys (no cmake, no C cross toolchain) and gives rustls a single provider, so static musl consumers on ring don't panic on an ambiguous provider. Precedence, for both the reqwest client and tonic: a rustls `CryptoProvider` the process installed, then ring, then aws-lc-rs (`--all-features` uses ring, as tonic does). Under `tls-ring` nospan builds the rustls `ClientConfig` itself (platform verifier, HTTP/1.1 ALPN), matching reqwest's own `rustls` setup. opentelemetry-otlp no longer brings its own reqwest TLS; nospan's client serves every OTLP/HTTP URL. With no usable provider that client fails each request ("TLS unavailable") and batches spill, instead of the exporter building its own client, which would panic. For gRPC over `https://` with no usable provider, the signal is dropped before tonic is asked to build a TLS config (it would panic). With no TLS feature at all, `https://` exports fail and spill. CI checks the ring-only tree has no `aws-lc*` on any target and runs `tests/tls.rs` under each feature set. The `nospan` CLI keeps aws-lc.
- **`process.executable.path` keeps no user name** (rz): the path often lies under the home directory (`~/.cargo/bin`, `~/go/bin`). It's recorded with this process's home as `~`, then scrubbed, so another user's `/home/<name>` becomes `/home/USER`: the same rule failure messages follow, with cases in `spec/redaction-vectors.json` (`local_path`). This applies to the invocation span and to a child program given as a path, in Rust and Go. It's kept rather than dropped because it shows which install ran (`~/.cargo/bin` vs `/usr/bin`), which `process.executable.name` can't.
