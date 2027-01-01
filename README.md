# nospan

OpenTelemetry for CLI tools, as a Rust crate and a Go module.

Each invocation of a tool becomes one span: the command path, the names of the flags that were set, the exit code and the duration. If the parent process (a shell script, CI, an agent host) set `TRACEPARENT`, the span joins that trace. A tool that starts other tools passes its context on the same way, so a whole chain of CLIs shows up as one trace.

Without configuration nothing happens: no exporter, no thread, no network.

## Configuration

Standard OpenTelemetry environment variables:

| Variable | Effect |
|---|---|
| `OTEL_EXPORTER_OTLP_ENDPOINT` | Turns export on. OTLP/HTTP protobuf to `<endpoint>/v1/traces` |
| `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT` | Turns export on, with this exact URL |
| `TRACEPARENT`, `TRACESTATE`, `BAGGAGE` | The parent context to join ([env-carrier spec](https://opentelemetry.io/docs/specs/otel/context/env-carriers/)) |
| `OTEL_SDK_DISABLED=true`, `OTEL_TRACES_EXPORTER=none` | Off |
| `OTEL_EXPORTER_OTLP_TIMEOUT` | Flush deadline at exit, in ms (default 2000). An unreachable collector costs at most about 100 ms (connect budget, no retries); see below |
| `OTEL_SERVICE_NAME`, `OTEL_RESOURCE_ATTRIBUTES` | Resource overrides |

One of our own:

| Variable | Effect |
|---|---|
| `NOSPAN_CAPTURE=off` | Records only the executable name and exit code. Can lower what the tool allows, never raise it |

`TRACEPARENT` alone doesn't turn export on; it's context, not a destination.

Telemetry never slows a command much: connecting to the collector (DNS, TCP and TLS) has a fixed 100 ms budget, and each batch gets one attempt with no retries. A collector that is down or unreachable adds about 100 ms at most. With `NOSPAN_SPOOL` set too, batches that fail to send go to the spool for `nospan ship`. Only a collector that accepts the connection and then answers slowly can use the whole flush deadline.

## What is recorded

By default: the command path (`tool deploy apply`) as the span name, the names of the flags set on the command line (`nospan.cli.flags`), the exit code, `error.type`, and the process attributes `process.executable.name`, `process.executable.path` (your home directory as `~`, no user name), `process.pid`, `process.parent_pid`, `process.args_count` and `process.interactive`.

Never recorded: flag values, positional arguments, environment values, stdout/stderr. Error messages passed to `fail`/`Fail` are scrubbed of credentials, tokens and secret assignments first (cases in [`spec/redaction-vectors.json`](spec/redaction-vectors.json)).

## Rust

```rust
use std::process::{Command, ExitCode};
use clap::Parser;

fn main() -> ExitCode {
    let tel = nospan::init(nospan::Config::new("tool", env!("CARGO_PKG_VERSION")));
    let cli: Cli = match tel.parse() { Ok(cli) => cli, Err(code) => return code };

    // Optional: tracing spans become children of the invocation span.
    use tracing_subscriber::layer::SubscriberExt;
    let _ = tracing::subscriber::set_global_default(tracing_subscriber::registry().with(tel.layer()));

    let mut child = Command::new("other-tool");
    nospan::propagate(&mut child); // child joins as a child span
    let code = run(cli);
    tel.finish(code)
}
```

Without the handle, deep in the tool: `nospan::end(code)` ends and flushes (a later `finish` does nothing), `nospan::exit(code)` also exits, `nospan::exec(&mut cmd)` (unix) hands the process over to another program after flushing (if the program is missing or not executable it returns that error first and leaves the span for the tool to end), and `nospan::start_command(program, args, ceiling)` starts a span for a child process. `propagate`, `child_env` and `start_command` use the current `tracing` span, else the invocation span, on any thread. Tools that match with their own `clap::Command` call `tel.record_matches(&cmd, &matches)` instead of `tel.parse()`. For a tokio `Command`, pass `cmd.as_std_mut()` to `propagate`. To flush when the user presses Ctrl-C or the process gets SIGTERM/SIGHUP, call `nospan::flush_on_signals()` after installing any handlers of your own (unix, opt-in; the process still dies by the signal). A tool with its own signal handling calls `nospan::exit_by_signal(sig)` from it instead.

Features: `clap`, `tracing` and `tls-aws-lc` (default); `metrics`, `grpc`. TLS provider: `tls-aws-lc` (default), `tls-ring`, or `tls-no-provider` (uses the rustls `CryptoProvider` your app installs before `init`). A ring-only build (`default-features = false, features = ["clap", "tracing", "tls-ring"]`) has no aws-lc anywhere in the graph. A provider the app installed always wins, then ring, then aws-lc. Without a usable provider, `https://` exports spill or are dropped, never panic.

### Depending on it

The crate isn't on crates.io yet. Depend on a release tag from the GitHub mirror; no login is needed:

```toml
[dependencies]
nospan = { git = "https://github.com/kjuulh/nospan", tag = "rust/v0.2.1" }
```

Rust release tags are `rust/vX.Y.Z` and always match the crate version, the same scheme as the Go module's `go/vX.Y.Z`. Tags are never moved; a fix gets a new version.

The companion CLI (`nospan ship|bundle|exec|traceparent`, see [docs/ci.md](docs/ci.md)):

```sh
cargo install --locked --git https://github.com/kjuulh/nospan --tag rust/v0.2.1 nospan-cli
```

## Go

```go
import (
    "go.kjuulh.io/nospan"
    nospancobra "go.kjuulh.io/nospan/cobra"
)

func main() {
    ctx, tel := nospan.Start(context.Background(), nospan.WithService("tool", version))
    defer tel.Recover()
    err := nospancobra.Execute(ctx, newRootCmd(), tel) // or tel.Flags(flag.CommandLine)
    tel.Fail(err)
    os.Exit(tel.Finish(exitCode(err)))
}
```

Child processes: `nospan.Inject(ctx, cmd)`.

## Layout

- `rust/`: the `nospan` crate
- `go/`: module `go.kjuulh.io/nospan`; `go/cobra/` is the separate module `go.kjuulh.io/nospan/cobra`
- `spec/`: cases both implementations must pass
- `collector/`: OpenTelemetry Collector configs (local forwarder with fan-out, redaction, span metrics, ai-workstation ingest)
- `docs/design.md`: design, decisions and milestones
- `docs/ci.md`: using nospan in CI pipelines

## License

MIT
