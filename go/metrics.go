package nospan

import (
	"context"
	"time"

	"go.opentelemetry.io/otel"
	"go.opentelemetry.io/otel/attribute"
	"go.opentelemetry.io/otel/metric"
	sdkmetric "go.opentelemetry.io/otel/sdk/metric"
	"go.opentelemetry.io/otel/sdk/metric/metricdata"
)

// meters records one data point per invocation. A manual reader with delta
// temporality is collected once, at Finish, so short-lived processes never
// start cumulative series of their own (§3.7).
type meters struct {
	provider    *sdkmetric.MeterProvider
	reader      *sdkmetric.ManualReader
	exporter    sdkmetric.Exporter
	duration    metric.Float64Histogram
	invocations metric.Int64Counter
	started     time.Time
}

func delta(sdkmetric.InstrumentKind) metricdata.Temporality { return metricdata.DeltaTemporality }

// newMeters returns nil unless the tool opted in and metrics have a
// destination.
func newMeters(ctx context.Context, k sink) (*meters, error) {
	if !k.s.metrics.enabled() {
		return nil, nil
	}
	exporter, err := k.metricExporter(ctx)
	if err != nil {
		return nil, err
	}
	m := &meters{
		reader:   sdkmetric.NewManualReader(sdkmetric.WithTemporalitySelector(delta)),
		exporter: exporter,
		started:  time.Now(),
	}
	m.provider = sdkmetric.NewMeterProvider(sdkmetric.WithReader(m.reader), sdkmetric.WithResource(k.res))
	return m, m.instruments(m.provider.Meter(scopeName, metric.WithInstrumentationVersion(version)))
}

// finish records the invocation, collects once and exports within ctx.
func (m *meters) finish(ctx context.Context, attrs []attribute.KeyValue) {
	set := metric.WithAttributes(attrs...)
	m.duration.Record(ctx, time.Since(m.started).Seconds(), set)
	m.invocations.Add(ctx, 1, set)
	var rm metricdata.ResourceMetrics
	err := m.reader.Collect(ctx, &rm)
	if err == nil {
		err = m.exporter.Export(ctx, &rm)
	}
	if err != nil {
		otel.Handle(err)
	}
	_ = m.exporter.Shutdown(ctx)
	_ = m.provider.Shutdown(ctx)
}
