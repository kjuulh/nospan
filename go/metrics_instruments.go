package nospan

import "go.opentelemetry.io/otel/metric"

// durationBuckets suit commands that take milliseconds to minutes.
var durationBuckets = []float64{0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1, 2.5, 5, 10, 30, 60, 120, 300, 600}

func (m *meters) instruments(meter metric.Meter) (err error) {
	m.duration, err = meter.Float64Histogram("nospan.command.duration",
		metric.WithUnit("s"),
		metric.WithDescription("Duration of the CLI invocation."),
		metric.WithExplicitBucketBoundaries(durationBuckets...))
	if err != nil {
		return err
	}
	m.invocations, err = meter.Int64Counter("nospan.command.invocations",
		metric.WithUnit("{invocation}"),
		metric.WithDescription("Number of CLI invocations."))
	return err
}
