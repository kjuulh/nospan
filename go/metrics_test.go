package nospan

import (
	"context"
	"os"
	"path/filepath"
	"testing"

	collectormetrics "go.opentelemetry.io/proto/otlp/collector/metrics/v1"
	metricspb "go.opentelemetry.io/proto/otlp/metrics/v1"
)

func newMetricsRequest() *collectormetrics.ExportMetricsServiceRequest {
	return &collectormetrics.ExportMetricsServiceRequest{}
}

func TestMetricsAreOptIn(t *testing.T) {
	dir := useSpool(t)
	_, tel := Start(context.Background())
	tel.Finish(0)
	if _, err := os.Stat(filepath.Join(dir, "metrics")); !os.IsNotExist(err) {
		t.Errorf("metrics written without WithMetrics: %v", err)
	}
}

func TestMetricsCollectedOnceAtFinish(t *testing.T) {
	dir := useSpool(t)
	_, tel := Start(context.Background(), WithMetrics())
	tel.RecordInvocation([]string{"demo", "deploy"}, nil)
	tel.Finish(3)
	reqs := spooled(t, dir, "metrics", newMetricsRequest)
	if len(reqs) != 1 {
		t.Fatalf("got %d metric files", len(reqs))
	}
	got := map[string]*metricspb.Metric{}
	for _, m := range reqs[0].ResourceMetrics[0].ScopeMetrics[0].Metrics {
		got[m.Name] = m
	}
	hist, count := got["nospan.command.duration"].GetHistogram(), got["nospan.command.invocations"].GetSum()
	if hist == nil || count == nil || got["nospan.command.duration"].Unit != "s" {
		t.Fatalf("metrics %v", got)
	}
	delta := metricspb.AggregationTemporality_AGGREGATION_TEMPORALITY_DELTA
	if hist.AggregationTemporality != delta || count.AggregationTemporality != delta {
		t.Error("temporality must be delta")
	}
	point := count.DataPoints[0]
	if point.GetAsInt() != 1 {
		t.Errorf("invocations %d", point.GetAsInt())
	}
	if attr(point.Attributes, "nospan.cli.command").GetStringValue() != "demo deploy" ||
		attr(point.Attributes, "error.type").GetStringValue() != "exit_3" ||
		attr(point.Attributes, "process.executable.name") == nil || attr(point.Attributes, "process.pid") != nil {
		t.Errorf("attributes %v", point.Attributes)
	}
}
