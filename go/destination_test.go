package nospan

import "testing"

func TestDestinationPerSignal(t *testing.T) {
	cases := map[string]struct {
		env        map[string]string
		logs, mets dest
	}{
		"generic endpoint": {
			map[string]string{"OTEL_EXPORTER_OTLP_ENDPOINT": "http://a:4318"},
			dest{url: "http://a:4318/v1/logs"}, dest{url: "http://a:4318/v1/metrics"},
		},
		"logs endpoint only": {
			map[string]string{"OTEL_EXPORTER_OTLP_LOGS_ENDPOINT": "http://l/x"},
			dest{url: "http://l/x"}, dest{},
		},
		"logs none": {
			map[string]string{"OTEL_EXPORTER_OTLP_ENDPOINT": "http://a", "OTEL_LOGS_EXPORTER": "none"},
			dest{}, dest{url: "http://a/v1/metrics"},
		},
		"spool only": {
			map[string]string{"NOSPAN_SPOOL": "/s"},
			dest{spool: "/s"}, dest{spool: "/s"},
		},
		"spill": {
			map[string]string{"NOSPAN_SPOOL": "/s", "OTEL_EXPORTER_OTLP_ENDPOINT": "http://a"},
			dest{url: "http://a/v1/logs", spool: "/s"}, dest{url: "http://a/v1/metrics", spool: "/s"},
		},
		"metrics none, spool": {
			map[string]string{"NOSPAN_SPOOL": "/s", "OTEL_METRICS_EXPORTER": "none"},
			dest{spool: "/s"}, dest{},
		},
	}
	for name, tc := range cases {
		s := resolve(envOf(tc.env))
		if s.logs != tc.logs || s.metrics != tc.mets {
			t.Errorf("%s: logs %+v metrics %+v", name, s.logs, s.metrics)
		}
	}
}

func TestMetricsAloneNeedOptIn(t *testing.T) {
	s := resolve(envOf(map[string]string{
		"OTEL_EXPORTER_OTLP_METRICS_ENDPOINT": "http://m", "OTEL_TRACES_EXPORTER": "none", "OTEL_LOGS_EXPORTER": "none",
	}))
	if s.optIn(false).anyEnabled() || !s.optIn(true).anyEnabled() {
		t.Error("metrics should enable telemetry only with WithMetrics")
	}
}

func TestSpoolOnlyEndpointNeverResolves(t *testing.T) {
	if got := (dest{spool: "/s"}).endpoint(signalLogs); got != "http://spool.invalid/v1/logs" {
		t.Errorf("got %q", got)
	}
}
