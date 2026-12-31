package nospan

import (
	"context"
	"os"
	"os/exec"
	"strings"

	"go.opentelemetry.io/contrib/propagators/envcar"
	"go.opentelemetry.io/otel/propagation"
	"go.opentelemetry.io/otel/trace"
)

// propagator is W3C trace context plus baggage.
var propagator = propagation.NewCompositeTextMapPropagator(propagation.TraceContext{}, propagation.Baggage{})

// extract reads the context the parent process passed in.
func extract(ctx context.Context) context.Context {
	return propagator.Extract(ctx, &envcar.Carrier{})
}

// ChildEnv returns TRACEPARENT/TRACESTATE/BAGGAGE entries ("KEY=value") for
// a child of the span in ctx. Empty when ctx holds no span, which is the
// case when telemetry is off.
func ChildEnv(ctx context.Context) []string {
	if !trace.SpanContextFromContext(ctx).IsValid() {
		return nil
	}
	var env []string
	carrier := &envcar.Carrier{SetEnvFunc: func(key, value string) {
		env = append(env, key+"="+value)
	}}
	propagator.Inject(ctx, carrier)
	return env
}

// Inject makes cmd a child of the span in ctx. A nil cmd.Env starts from
// os.Environ(). Inherited context variables are replaced, so the child does
// not attach to this process's parent. Does nothing when telemetry is off.
func Inject(ctx context.Context, cmd *exec.Cmd) {
	pairs := ChildEnv(ctx)
	if len(pairs) == 0 {
		return
	}
	if cmd.Env == nil {
		cmd.Env = os.Environ()
	}
	cmd.Env = append(withoutContext(cmd.Env), pairs...)
}

func withoutContext(env []string) []string {
	fields := map[string]bool{}
	for _, field := range propagator.Fields() {
		fields[envcar.NormalizeKey(field)] = true
	}
	kept := make([]string, 0, len(env))
	for _, entry := range env {
		key, _, _ := strings.Cut(entry, "=")
		if !fields[key] {
			kept = append(kept, entry)
		}
	}
	return kept
}
