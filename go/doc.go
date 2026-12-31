// Package nospan is OpenTelemetry for CLI tools.
//
// Each invocation becomes one span. If the parent process set TRACEPARENT,
// the span joins that trace. Without a destination in the environment
// (OTEL_EXPORTER_OTLP_ENDPOINT or OTEL_EXPORTER_OTLP_TRACES_ENDPOINT) the
// package is inert: no exporter, no goroutines, no network.
//
//	func main() {
//		ctx, tel := nospan.Start(context.Background(), nospan.WithService("tool", version))
//		defer tel.Recover()
//		err := run(ctx)
//		os.Exit(tel.Finish(exitCode(err)))
//	}
//
// By default only the command path and the names of flags that were set are
// recorded. Argument values, positional arguments and environment values are
// never recorded.
package nospan
