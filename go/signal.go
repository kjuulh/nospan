package nospan

// signal names one OTLP signal: its spool directory and URL path segment,
// and its infix in OTEL_* variable names.
type signal struct {
	name  string // traces, logs, metrics
	upper string // TRACES, LOGS, METRICS
}

var (
	signalTraces  = signal{"traces", "TRACES"}
	signalLogs    = signal{"logs", "LOGS"}
	signalMetrics = signal{"metrics", "METRICS"}
)
