package nospan

import (
	"net/http"
	"time"

	"go.opentelemetry.io/otel/exporters/otlp/otlplog/otlploghttp"
	"go.opentelemetry.io/otel/exporters/otlp/otlpmetric/otlpmetrichttp"
	"go.opentelemetry.io/otel/exporters/otlp/otlptrace/otlptracehttp"
)

// retryConfig has the fields of every exporter's RetryConfig, so it
// converts to each of them.
type retryConfig = struct {
	Enabled                                      bool
	InitialInterval, MaxInterval, MaxElapsedTime time.Duration
}

// exporterOptions names one OTLP exporter package's option builders. The
// gRPC exporters have neither: they read the endpoint, TLS and headers
// from the standard env themselves.
type exporterOptions[O any] struct {
	endpoint func(string) O
	timeout  func(time.Duration) O
	client   func(*http.Client) O
	retry    func(retryConfig) O
}

func newOptions[O any, R ~retryConfig](
	endpoint func(string) O, timeout func(time.Duration) O, client func(*http.Client) O, retry func(R) O,
) exporterOptions[O] {
	return exporterOptions[O]{endpoint, timeout, client, func(r retryConfig) O { return retry(R(r)) }}
}

func newGRPCOptions[O any, R ~retryConfig](timeout func(time.Duration) O, retry func(R) O) exporterOptions[O] {
	return exporterOptions[O]{timeout: timeout, retry: func(r retryConfig) O { return retry(R(r)) }}
}

// build: OTLP to d. Retries stop at the flush deadline, so a dead
// collector cannot hold up exit. With a spool the transport reports
// success, so retries never happen.
func (e exporterOptions[O]) build(s settings, d dest, sig signal, sp *spool) []O {
	opts := []O{
		e.timeout(s.flushTimeout),
		e.retry(retryConfig{true, 100 * time.Millisecond, 500 * time.Millisecond, s.flushTimeout}),
	}
	if e.endpoint == nil {
		return opts
	}
	opts = append(opts, e.endpoint(d.endpoint(sig)))
	if c := httpClient(s, d, sig, sp); c != nil {
		opts = append(opts, e.client(c))
	}
	return opts
}

var (
	traceOptions = newOptions(otlptracehttp.WithEndpointURL, otlptracehttp.WithTimeout,
		otlptracehttp.WithHTTPClient, otlptracehttp.WithRetry)
	logOptions = newOptions(otlploghttp.WithEndpointURL, otlploghttp.WithTimeout,
		otlploghttp.WithHTTPClient, otlploghttp.WithRetry)
	metricOptions = newOptions(otlpmetrichttp.WithEndpointURL, otlpmetrichttp.WithTimeout,
		otlpmetrichttp.WithHTTPClient, otlpmetrichttp.WithRetry)
)
