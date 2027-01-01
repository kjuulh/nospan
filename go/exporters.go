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
// gRPC exporters have no endpoint or client: they read the endpoint, TLS
// and headers from the standard env themselves, and get the connect
// budget through connect instead.
type exporterOptions[O any] struct {
	endpoint func(string) O
	timeout  func(time.Duration) O
	client   func(*http.Client) O
	retry    func(retryConfig) O
	connect  func() O
}

func newOptions[O any, R ~retryConfig](
	endpoint func(string) O, timeout func(time.Duration) O, client func(*http.Client) O, retry func(R) O,
) exporterOptions[O] {
	return exporterOptions[O]{endpoint, timeout, client, func(r retryConfig) O { return retry(R(r)) }, nil}
}

func newGRPCOptions[O any, R ~retryConfig](timeout func(time.Duration) O, retry func(R) O, connect func() O) exporterOptions[O] {
	return exporterOptions[O]{timeout: timeout, retry: func(r retryConfig) O { return retry(R(r)) }, connect: connect}
}

// build: OTLP to d. Retries are off: a CLI exits right after one attempt,
// and durability comes from the NOSPAN_SPOOL spill, not from retrying
// against a dead collector. The request timeout is the flush deadline;
// reaching the collector has the much shorter connectTimeout.
func (e exporterOptions[O]) build(s settings, d dest, sig signal, sp *spool) []O {
	opts := []O{e.timeout(s.flushTimeout), e.retry(retryConfig{Enabled: false})}
	if e.endpoint == nil {
		return append(opts, e.connect())
	}
	return append(opts, e.endpoint(d.endpoint(sig)), e.client(httpClient(s, d, sig, sp)))
}

var (
	traceOptions = newOptions(otlptracehttp.WithEndpointURL, otlptracehttp.WithTimeout,
		otlptracehttp.WithHTTPClient, otlptracehttp.WithRetry)
	logOptions = newOptions(otlploghttp.WithEndpointURL, otlploghttp.WithTimeout,
		otlploghttp.WithHTTPClient, otlploghttp.WithRetry)
	metricOptions = newOptions(otlpmetrichttp.WithEndpointURL, otlpmetrichttp.WithTimeout,
		otlpmetrichttp.WithHTTPClient, otlpmetrichttp.WithRetry)
)
