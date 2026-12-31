// Package nospan is OpenTelemetry for CLI tools.
//
// Each invocation becomes one span. If the parent process set TRACEPARENT,
// the span joins that trace. Without a destination in the environment
// (OTEL_EXPORTER_OTLP_ENDPOINT, a signal-specific endpoint, or NOSPAN_SPOOL)
// the package is inert: no exporter, no goroutines, no files, no network.
//
//	func main() {
//		ctx, tel := nospan.Start(context.Background(), nospan.WithService("tool", version))
//		defer tel.Recover()
//		slog.SetDefault(slog.New(tel.Handler(slog.NewTextHandler(os.Stderr, nil))))
//		err := run(ctx)
//		os.Exit(tel.Finish(exitCode(err)))
//	}
//
// NOSPAN_SPOOL=<dir> writes each OTLP request body to a file under <dir>
// (spec/spool.md) for `nospan ship` to send later. With an endpoint set too,
// only batches that fail to send are written there.
//
// By default only the command path and the names of flags that were set are
// recorded. Argument values, positional arguments and environment values are
// never recorded; WithAllowFlags opts in to the values of named flags.
package nospan
