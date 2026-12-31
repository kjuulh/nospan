package nospan

import (
	"context"
	"os"

	"go.opentelemetry.io/otel"
	sdktrace "go.opentelemetry.io/otel/sdk/trace"
	"go.opentelemetry.io/otel/trace"
)

// scopeName is the instrumentation scope of everything nospan emits.
const scopeName = "go.kjuulh.io/nospan"

// Start begins the invocation span from the process environment. The
// returned context holds the span; pass it to child spans and to Inject.
// When telemetry is off, ctx is returned unchanged and nothing starts.
func Start(ctx context.Context, opts ...Option) (context.Context, *Telemetry) {
	cfg := newConfig(opts)
	s := resolve(os.LookupEnv).optIn(cfg.metrics)
	if !s.anyEnabled() {
		return ctx, &Telemetry{}
	}
	errs := installErrorHandler(os.LookupEnv)
	pipes, err := newPipelines(ctx, cfg, s)
	if err != nil {
		return ctx, &Telemetry{}
	}
	ctx, span := startSpan(extract(ctx), pipes.traces)
	st := &state{
		span:    span,
		pipes:   pipes,
		capture: cfg.ceiling().loweredBy(s.capture),
		allowed: cfg.allowed,
		timeout: s.flushTimeout,
		errors:  errs,
	}
	return ctx, &Telemetry{st: st}
}

// startSpan starts the root span and installs the provider globally.
func startSpan(ctx context.Context, provider *sdktrace.TracerProvider) (context.Context, trace.Span) {
	otel.SetTracerProvider(provider)
	otel.SetTextMapPropagator(propagator)
	tracer := provider.Tracer(scopeName, trace.WithInstrumentationVersion(version))
	return tracer.Start(ctx, executableName(),
		trace.WithSpanKind(trace.SpanKindInternal),
		trace.WithAttributes(processAttributes()...),
		trace.WithAttributes(ciAttributes(os.LookupEnv)...),
	)
}
