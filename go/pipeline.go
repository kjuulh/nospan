package nospan

import (
	"context"
	"sync"

	"go.opentelemetry.io/otel/attribute"
	sdklog "go.opentelemetry.io/otel/sdk/log"
	"go.opentelemetry.io/otel/sdk/resource"
	sdktrace "go.opentelemetry.io/otel/sdk/trace"
)

// pipelines holds one provider per enabled signal; nil fields are off.
// The tracer provider always exists, exporting only when traces have a
// destination, so logs and child processes get trace ids either way.
type pipelines struct {
	traces *sdktrace.TracerProvider
	logs   *sdklog.LoggerProvider
	meters *meters
	spool  *spool
}

func newPipelines(ctx context.Context, cfg config, s settings) (*pipelines, error) {
	res, err := newResource(ctx, cfg)
	if err != nil {
		return nil, err
	}
	p := &pipelines{spool: newSpool(s.spool)}
	if err := p.build(ctx, sink{s: s, spool: p.spool, res: res}); err != nil {
		p.shutdown(ctx)
		return nil, err
	}
	return p, nil
}

// build creates each provider; a signal without a destination stays nil.
func (p *pipelines) build(ctx context.Context, k sink) (err error) {
	if p.traces, err = k.tracerProvider(ctx); err != nil {
		return err
	}
	if p.logs, err = k.loggerProvider(ctx); err != nil {
		return err
	}
	p.meters, err = newMeters(ctx, k)
	return err
}

// shutdown flushes traces and logs in parallel within ctx. Metrics are
// collected and exported separately, by meters.finish.
func (p *pipelines) shutdown(ctx context.Context) {
	var wg sync.WaitGroup
	if p.traces != nil {
		wg.Go(func() { _ = p.traces.Shutdown(ctx) })
	}
	if p.logs != nil {
		wg.Go(func() { _ = p.logs.Shutdown(ctx) })
	}
	wg.Wait()
}

// newResource lets later sources win: OTEL_SERVICE_NAME and
// OTEL_RESOURCE_ATTRIBUTES override the names given in code.
func newResource(ctx context.Context, cfg config) (*resource.Resource, error) {
	return resource.New(ctx,
		resource.WithAttributes(
			attribute.String("service.name", cfg.serviceName),
			attribute.String("service.version", cfg.serviceVersion),
		),
		resource.WithFromEnv(),
		resource.WithTelemetrySDK(),
	)
}
