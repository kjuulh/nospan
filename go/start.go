package nospan

import (
	"context"
	"os"

	"go.opentelemetry.io/otel"
	"go.opentelemetry.io/otel/trace"
)

type config struct {
	serviceName    string
	serviceVersion string
	capture        Capture
}

// Option configures Start.
type Option func(*config)

// WithService sets service.name (unless OTEL_SERVICE_NAME or
// OTEL_RESOURCE_ATTRIBUTES sets it) and service.version.
func WithService(name, version string) Option {
	return func(c *config) {
		c.serviceName, c.serviceVersion = name, version
	}
}

// WithCapture sets the most this tool allows to be recorded. Defaults to
// CaptureNames.
func WithCapture(capture Capture) Option {
	return func(c *config) { c.capture = capture }
}

// Start begins the invocation span from the process environment. The
// returned context holds the span; pass it to child spans and to Inject.
// When telemetry is off, ctx is returned unchanged and nothing starts.
func Start(ctx context.Context, opts ...Option) (context.Context, *Telemetry) {
	cfg := config{serviceName: executableName(), capture: CaptureNames}
	for _, opt := range opts {
		opt(&cfg)
	}
	s := resolve(os.LookupEnv)
	if s.traces.url == "" {
		return ctx, &Telemetry{}
	}
	provider, err := newProvider(ctx, cfg, s.traces.url, s.flushTimeout)
	if err != nil {
		return ctx, &Telemetry{}
	}
	otel.SetTracerProvider(provider)
	otel.SetTextMapPropagator(propagator)
	tracer := provider.Tracer("go.kjuulh.io/nospan", trace.WithInstrumentationVersion(version))
	ctx, span := tracer.Start(extract(ctx), executableName(),
		trace.WithSpanKind(trace.SpanKindInternal),
		trace.WithAttributes(processAttributes()...),
	)
	st := &state{
		span:     span,
		provider: provider,
		capture:  cfg.capture.loweredBy(s.capture),
		timeout:  s.flushTimeout,
	}
	return ctx, &Telemetry{st: st}
}
