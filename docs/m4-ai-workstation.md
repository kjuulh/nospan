# nospan M4 in ai-workstation: run telemetry design

Sources: ai-workstation @8a37dc6, nospan @7c4fa41 (docs/design.md §3.8, D9, §6 M4, §11; collector/ingest.yaml; spec/spool.md).
Paths are relative to `crates/workstation-infrastructure/src` unless they say otherwise.

## Findings
- **Run execution:** `tools.rs` `review()` (l.125) builds `Operation::Run` and a `Shell` (l.88). `Proposal::execute` (l.396) calls `tools/command.rs` `run()` (l.58). That function builds a clean env (`scoped`, l.183: `env_clear` + PATH/HOME/LANG) and runs `bash -ec sandbox.bash`. The script pins every mount (`pin`) and finishes with `exec bwrap --unshare-all … --remount-ro /` (l.239+). Host mode is `command.rs` `host()` (l.160), with the service env from `workstation-server/src/config.rs` `host_environment()` (l.68). Env/mount owner: `tools/environment.rs` (`Environment::for_lease`, `shell`, `credential_shell`, `host_shell`).
- **Network:** every agent lease has a session home, so every agent Run gets `--share-net` (`sandbox.bash` l.163): the **host** network namespace. So any sandbox can POST to `127.0.0.1:4319` directly. D3 accepts that risk.
- **Identity:** `workstation-domain/src/task.rs` `Conversation` (task `id`, `agent.id`, `agent.parent_agent`, `role`, `thread`, `workspace`). `WorkspaceView` (`workstation-domain/src/workspace.rs` l.53) has the workspace `id` and `project`; scratch is `WorkspaceTarget::Scratch(task)`. A lease doesn't know any of this today: `agent.rs` `Link::launch` (l.177) → `start_local` (l.50) → `WorkspaceExecution::claim` (`workspace/session.rs` l.111) passes only the target.
- **Turns:** prompts go out through `Owner::send` (`workstation-features/src/commands/owner/session.rs` l.48). A turn ends with the bridge `done` event (`agent.rs` l.373), with idle in `after_event` (`owner/events.rs` l.81), or with `disconnect` (session.rs l.55).
- **Jobs:** `tools/jobs.rs`. In job mode the in-sandbox wrapper reports the foreground status. `adopt` (l.314) turns the still-running sandbox into a job, and `Sandbox` (l.368) keeps its mounted `SessionDir`s alive until `supervise` (l.375) ends. `Jobs::close` (l.245) runs when the lease's `Environment` drops.
- **Per-lease dir:** `sessions.rs` `SessionDir` (`$WORKSTATION_HOME/sessions/lease-*`, 0700, flock). It is removed on drop with `removal::remove_tree` (O_NOFOLLOW, dirfd-relative), and startup sweeps orphans.
- **Existing observability:** no OpenTelemetry and no `tracing` setup. Logging is `eprintln!` to the journal. `workstation-features/src/traffic.rs` counts calls (no content). `tracing` appears only transitively.
- **Config:** env vars read in `workstation-server/src/config.rs` (`Config::read`), loaded from the systemd unit's env file (`web.env`). `deploy/systemd/ai-workstation.service.d/release.conf` holds only ExecStart/stop settings. `forest.cue` is the release pipeline only, with no runtime config.
- **Dependencies already present:** `reqwest` 0.12 (rustls), `nix` (fs), `getrandom`, and `buffa` 0.9 + `connectrpc-build` (protoc codegen). buffa decodes with `DecodeOptions` that bound both input size and **element memory** (default 32 MiB), which addresses protobuf bombs directly.

## Design
**Enablement.** `Config::read` gains `config/telemetry.rs`, which parses only standard variables:
- `OTEL_SDK_DISABLED`;
- `OTEL_EXPORTER_OTLP_{,TRACES_,LOGS_}ENDPOINT`, `…HEADERS` and `…TIMEOUT` (default 10 s, per the OTLP spec);
- `OTEL_EXPORTER_OTLP_PROTOCOL` (must be unset or `http/protobuf`);
- `OTEL_SERVICE_NAME` (default `ai-workstation`) and `OTEL_RESOURCE_ATTRIBUTES`.

With no endpoint, `Telemetry` is `None` and everything below is skipped: no spool dir, no mount, no env, no worker task, no spans. No new `WORKSTATION_*` or `NOSPAN_*` setting on the host. `State` opens one `Telemetry` handle and hands it to `WorkspaceExecution` and `Owners` (AGENTS.md composition rule).

**Traces.**
- One trace per agent turn. The root span is `workstation.turn` (INTERNAL). `LiveSession::begin_turn()` starts it, called from `Owner::send` for `prompt` commands. It ends on `done`/`interrupted`/`failed`, or when the session drops.
- Each local `Run` gets a CLIENT span `workstation.run`, a child of the turn span, started in `Proposal::execute`. Attributes:
  - authoritative identity: `workstation.{task,agent,workspace,project,run}.id`, `workstation.agent.role`;
  - `workstation.execution.mode` = `sandbox|credentials|host`, plus the provider `workstation.tool.call_id`;
  - `process.exit.code`, with Error status and `error.type` when the code is non-zero (CLI semconv).
- No command text (nospan D8). The `run.id` is a host UUIDv4, and ids come from `getrandom`. The host builds OTLP protos itself and POSTs them; no SDK.
- Identity flows as `telemetry::Identity`: built in `Link::launch` from `Conversation`, then passed through `Launch` → `claim` → `Environment::for_lease`. Turn context reaches the run via `LiveSession`, then `Lease::review_streaming`, then the `Shell`.

**Spool (sandbox).** Per Run, the host creates `<lease>/spool/<run-id>/` (0700) inside the `SessionDir`, so lease drop and the startup sweep clean it up. `command.rs` passes `WORKSTATION_SPOOL=<host path>`, `WORKSTATION_TRACEPARENT` and `WORKSTATION_TRACESTATE` to the script. This is the internal script protocol, like `WORKSTATION_CPU_SCOPE`, not a setting. `sandbox.bash`:
- checks `^00-[0-9a-f]{32}-[0-9a-f]{16}-01$`;
- runs `pin "$spool" --bind-fd /workstation-telemetry directory` before `--remount-ro /`;
- adds `--setenv NOSPAN_SPOOL /workstation-telemetry --setenv TRACEPARENT … [--setenv TRACESTATE …]`;
- unsets the `WORKSTATION_*` variables so the inner command doesn't inherit them.

No `OTEL_*`, endpoint or header is ever set. Operator terminals and remote runners get no spool.

**Host mode.** `host_environment()` additionally drops `OTEL_*`, `NOSPAN_*`, `TRACEPARENT`, `TRACESTATE` and `BAGGAGE`; `OTEL_EXPORTER_OTLP_HEADERS` may hold credentials and would otherwise reach the transcript. `host()` then sets `NOSPAN_SPOOL=<lease>/spool/<run-id>` (the real host path) and `TRACEPARENT`. Ingest is identical, stamped `execution.mode=host`. Host mode is no trust boundary: the command runs as the service user and can read the env file or post to :4319 itself. Processes left behind keep writing, so the host-mode spool is ingested at exit and again at lease drop, then removed.

**Jobs.**
- The run span ends at foreground exit; that is the tool call. If the run detached, the span gets `workstation.job.id`, and a `workstation.job` span (INTERNAL, child of the run, same trace) runs from `adopt` to `supervise`'s `End`, with status Finished, Stopped or Lost.
- The run's `RunSpool` guard moves into `jobs::Sandbox` next to `_mounted`.
- Ingest is event-driven, with no timer (AGENTS.md: no speculative intervals): at foreground exit, on each `Jobs` call addressing the job, at job end, and at `Jobs::close`.

**Ingester.** One in-process tokio task owned by `Telemetry`, with an mpsc queue of `RunSpool` handles (path + identity + run trace id/span id + start time; the data stays on disk). It runs after the tool result is returned, so a Run never waits on telemetry. Processing is serial, with one file in memory at a time.
1. **Safe read** (`telemetry/reader.rs`, modelled on `removal.rs` and `uploads.rs`):
   - open the spool root and each `{traces,logs}` dir with `O_DIRECTORY|O_NOFOLLOW|O_CLOEXEC` (`nix::openat`), relative to the parent fd;
   - list with `nix::dir::Dir` on the fd and accept only names `*.pb`;
   - open each file `O_RDONLY|O_NOFOLLOW|O_NONBLOCK|O_CLOEXEC` (a FIFO can't block us), `fstat` the fd, and require `S_ISREG`, `nlink == 1` and size ≤ cap;
   - read at most cap+1 bytes from the fd.

   Never reuse nospan-cli's path-based `spool::list`: `spool.join("traces")` follows a symlinked signal dir.
2. **Caps:**
   - per run, 10,000 files and 64 MiB, from the spool spec's fixed caps (`spec/spool.md`);
   - per file, 20 MiB, the collector `otlp` receiver's default `max_request_body_size`, beyond which it would reject the POST anyway;
   - decode with buffa `DecodeOptions::with_max_message_size(20 MiB)` and the default recursion limit (100) and element-memory budget (32 MiB).

   Over-cap files are dropped whole and counted. Excess files are left for directory removal.
3. **Decode** `ExportTraceServiceRequest` / `ExportLogsServiceRequest`. Failure drops the file. Unknown fields aren't re-encoded. `metrics/` files are counted as dropped (D9).
4. **Stamp** (`telemetry/stamp.rs`, pure):
   - on every Resource, move any claimed `workstation.*` key, and `service.name` when it equals the host's, to `untrusted.<key>`;
   - set the authoritative identity keys and `workstation.ingest.source=spool`.
5. **Filter:**
   - drop spans and log records whose `trace_id` ≠ the run's trace id; logs with an empty trace id are kept;
   - drop spans whose `span_id` equals a host span id;
   - drop spans whose parent is a host span other than this run's or job's;
   - clamp start/end into `[run start, ingest time]` and mark `workstation.ingest.clamped`. bwrap shares `CLOCK_REALTIME`, so no skew allowance is needed.
6. **Forward:** POST `/v1/traces` and `/v1/logs` with reqwest 0.12, `application/x-protobuf`, no redirects, and the configured headers. Retries: one attempt. Failure (network, 4xx or 5xx) drops the rest of that run and logs one journal line with the counts (reason, never content). The collector's persistent queue holds the retries. Then remove the per-run dir with `removal::remove_tree`.

**Disk.** No new exhaustion vector. The sandbox can already fill its writable home and /tmp in the same `SessionDir`. The ingester never reads past the caps. Spools die with the lease or the startup sweep. Shutdown doesn't drain the queue: the 23 s budget in `workstation-server/src/runtime.rs` belongs to turns.

**Collector.** Run `forwarder.yaml + redaction.yaml + ingest.yaml` on 127.0.0.1:4319, and point `OTEL_EXPORTER_OTLP_ENDPOINT` at it in `web.env`. Upstream credentials stay in the collector. No auth on 4319 (D3, accepted risk). `transform/verify` deletes any incoming `workstation.verified`, then sets it to `host-stamped` where the resource has `workstation.run.id` and to `unverified` elsewhere. So the host must put `workstation.run.id` on the **resource** of the run and job spans it posts, and turn spans (no run) read `unverified`.

**Visibility.** M4 has no UI. Data appears in the operator's trace backend: turn → runs → tool spans, searchable by `workstation.task.id`. Journal lines report dropped-file counts. Transcript links need a backend URL template, a new setting, so they're deferred.

## Threats → controls
- Spoofed identity: the host overwrites identity and prefixes claims with `untrusted.`; foreign trace ids, host-span-id collisions and parents pointing at other runs are dropped. Direct POST to :4319 is accepted (D3); it reads `workstation.verified=unverified` unless it forges `workstation.run.id`.
- Huge files and spool floods: fd-based size checks, per-file/run caps and reading at most cap+1 bytes.
- Protobuf bombs: buffa's size, recursion and element-memory budgets. Spools are uncompressed by spec (no codec), so no decompression bombs.
- Symlinks, FIFOs and devices: dirfd + `O_NOFOLLOW` at every level, `S_ISREG` on the fd. Hardlinks need the same mount (`EXDEV` across binds); also require `nlink == 1`.
- Timestamp abuse: clamping. Ingest order uses names only for ordering, never for trust.
- PII: no command text or env. Tool data passes `redaction.yaml`, which misses resource attributes and span names (collector/README.md).
- Prompt injection: span data is never sent to agents in M4. A later UI or agent tool must escape it and label it untrusted.

## Dependencies
- Vendor the OTLP `.proto` files (opentelemetry-proto v1.x, Apache-2.0) into `proto/opentelemetry/` and generate messages with the existing buffa/connectrpc codegen in a new `crates/workstation-otlp`. No new runtime crates. Check that the codegen can emit messages only.
- Alternative: `opentelemetry-proto 0.33` (`default-features=false, gen-tonic-messages, trace, logs`) + `prost 0.14`. That pulls `opentelemetry_sdk` in, and prost has no element budget.
- **No nospan dependency.** The host is a server, not a CLI. The nospan library is CLI-shaped (process-env init, blocking reqwest 0.13, opentelemetry 0.33). rz git needs a login, which CI lacks. The contract is `spec/spool.md`. Conformance uses spool fixtures written by nospan's Rust and Go writers and committed under `crates/workstation-infrastructure/tests/fixtures/spool/`, plus `scripts/` to regenerate them with a locally installed `nospan`. Revisit once nospan is on crates.io.

## Test plan
- Unit:
  - traceparent formatting and validation;
  - stamping (claims moved, reserved `service.name`);
  - filters: foreign trace id, span-id collision, parent pointing at another run;
  - clamping;
  - caps: file 10,001, 64 MiB + 1, a 20 MiB + 1 file;
  - decode failure and an element-memory bomb (millions of empty `KeyValue`s);
  - reader: symlinked file, signal dir and root; FIFO; `nlink == 2`; subdirectory; `.tmp`/non-`.pb`; a file swapped between list and open.
- Inert: with no `OTEL_*`, a sandboxed `env` shows no `NOSPAN_SPOOL`/`TRACEPARENT`, there is no `/workstation-telemetry` and no spool dir, and no task is spawned.
- Sandbox (existing `tools/command/tests.rs` style, real bwrap): the env is present; only `/workstation-telemetry` becomes newly writable; spans written there reach a fixture OTLP receiver (axum in test-support) stamped, alongside the host run span. A collector that is down leaves the Run result unchanged.
- Host mode: `host_environment` strips `OTEL_*` (extend its test); spool/TRACEPARENT present; run `scripts/test-host-mode`.
- Jobs: a detached writer is ingested on a `Jobs` call, at job end and at lease close; the job span carries its `End`.
- Turn: a turn span wraps parallel runs; a remote session emits a turn span and no run spans.
- Manual: otelcol-contrib v0.167 with the three yaml files and a nospan-instrumented CLI inside a Run.

## PR steps (each: codebench compare must not worsen; files ≤150 lines, fns <60, CC ≤10, tests in `tests.rs`)
1. Refactor only: `tools/command.rs` (251 lines): move `host()` to `command/host.rs`. `tools.rs` (462): move `Shell`/`SharedUnreadable` to `tools/shell.rs`. `tools/jobs.rs` (604): move `Capture`/`Log` to `jobs/capture.rs`. `config.rs` (149): move `host_environment` to `config/host_env.rs`.
2. Host env: strip `OTEL_*`/`NOSPAN_*`/trace context from host mode. Useful on its own.
3. `workstation-otlp` crate: vendored protos, codegen, a `decode_bounded` helper and its tests.
4. `telemetry/{config,export}.rs`: OTEL env parsing, loopback check and the POST exporter; `State` wiring; still inert by default.
5. `telemetry/{ids,span}.rs` + `agent/turn.rs`: turn and run spans, and `Identity` plumbing. No spool yet.
6. `telemetry/{reader,stamp}.rs`: safe reader and pure stamping/filters, with full tests; not wired.
7. `telemetry/{spool,worker}.rs`: sandbox mount/env (`sandbox.bash`), the ingest queue after each Run, and the host-mode spool.
8. Jobs: spool guard in `jobs::Sandbox`, the job span, and the ingest triggers.
9. Docs: `docs/decisions/run-telemetry.md`, `docs/reference/telemetry.md`, rows in `configuration.md` and `host-mode.md`, the index; OKF validate.

**D3 unix socket (checked against otelcol v0.167.0 source).** `config/confighttp/generated_config.go` `ServerConfig.NetAddr` is a squashed `confignet.AddrConfig`. Its doc says transport `tcp|tcp4|tcp6|unix`; `server.go` `ToListenerWithOptions` calls `NetAddr.Listen`. So the `otlp` receiver accepts:
`protocols: {http: {transport: unix, endpoint: /path/otlp.sock}}`. The default body limit is 20 MiB (`defaultMaxRequestBodySize`, `server.go` l.36).
reqwest 0.12.28 (already locked) has `ClientBuilder::unix_socket`. Caveats:
- `OTEL_EXPORTER_OTLP_ENDPOINT` only defines http(s) URLs, so selecting a socket needs a non-standard scheme or a new setting (operator decision).
- Use a filesystem socket, never an abstract one: abstract sockets belong to the network namespace, which `--share-net` sandboxes share.
- Put it in a 0700 directory that no sandbox mount covers. Host-mode commands, and a shared host path that lists it, can still reach it.
- The token (D3 recommendation) needs no new setting name and also works for TCP. The socket avoids a secret.

## Operator decisions (recommendation first)
- D1 Implement nospan D9 here: a new writable bind mount into every agent sandbox is a trust-boundary change. **Yes.**
- D2 Enable only via standard `OTEL_*` in `web.env`. **Yes; no new settings.**
- D3 Auth on :4319. **Decided 2026-12-31: loopback only, no token, no unix socket.** Accepted risk: sandboxes share the host netns, so a Run can POST directly and skip identity stamping. The collector marks resources without `workstation.run.id` as `workstation.verified=unverified` (always collector-set). A forged `run.id` can't be detected. The `bearertokenauth` and unix-socket options (above) were declined.
- D4 Protobuf: **vendored OTLP protos via buffa** (no new crates), rather than opentelemetry-proto + prost.
- D5 nospan as a dependency: **none; committed fixtures.** Alternatives: a git dep on the public GitHub mirror (if it exists), or publish nospan first.
- D6 Run span content: **`workstation.run`, exit code, mode; no command text.**
- D7 Trace scope: **one trace per turn**, not per task (tasks last days).
- D8 Caps: **10,000 files / 64 MiB per run (spool spec), 20 MiB per file (collector default), buffa's 32 MiB element budget; no separate span-count cap** (AGENTS.md "no speculative limits"). Add one if an incident shows a need.
- D9 Signals: **traces + logs**; metrics counted and dropped until a later step.
- D10 Failure: **one attempt, drop + journal count, never affects the Run.**
- D11 UI: **none in M4**; trace links later, which need a URL-template setting.
- D12 Remote runners and operator terminals: **out of scope (no spool).**
- D13 Run tool description: **unchanged**; agents don't need to know.

## Open risks
- Runs in the same turn share a trace id, so a spool could forge spans under a sibling run's own children. The authoritative `run.id` on each resource is the ground truth.
- Host mode can't be contained. With D3's accepted risk, any sandbox can inject anything on :4319; only spans marked `host-stamped` and not forging `run.id` keep nospan's §3.8 promise. Turn spans read `unverified` because they have no run id.
- Queued ingests are lost on restart. Long jobs are only seen when polled or ended, and their writers drop data at the 64 MiB cap.
- buffa's element budget must charge generated repeated-message decoding, as its docs claim. Pin a test.
- `redaction.yaml` doesn't cover span names or resource attributes from untrusted tools.
- Spans that end after their turn span render oddly in some backends.
