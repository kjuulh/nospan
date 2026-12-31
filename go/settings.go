package nospan

import (
	"strconv"
	"strings"
	"time"
)

// lookupFunc reads one environment variable, like os.LookupEnv.
type lookupFunc func(string) (string, bool)

// settings is what the environment says about telemetry.
type settings struct {
	traces, logs, metrics dest
	spool                 string // NOSPAN_SPOOL; empty means none
	flushTimeout          time.Duration
	capture               string
	env                   lookupFunc
}

const defaultFlush = 2 * time.Second

func resolve(env lookupFunc) settings {
	s := settings{
		spool:        get(env, "NOSPAN_SPOOL"),
		flushTimeout: flushTimeout(env),
		capture:      get(env, "NOSPAN_CAPTURE"),
		env:          env,
	}
	s.traces = destination(env, signalTraces, s.spool)
	s.logs = destination(env, signalLogs, s.spool)
	s.metrics = destination(env, signalMetrics, s.spool)
	return s
}

// optIn drops the metrics destination unless the tool called WithMetrics.
func (s settings) optIn(metrics bool) settings {
	if !metrics {
		s.metrics = dest{}
	}
	return s
}

// anyEnabled reports whether at least one signal has somewhere to go.
func (s settings) anyEnabled() bool {
	return s.traces.enabled() || s.logs.enabled() || s.metrics.enabled()
}

func flushTimeout(env lookupFunc) time.Duration {
	for _, key := range []string{"OTEL_EXPORTER_OTLP_TRACES_TIMEOUT", "OTEL_EXPORTER_OTLP_TIMEOUT"} {
		ms, err := strconv.ParseUint(get(env, key), 10, 63)
		if err == nil {
			if ms == 0 {
				return defaultFlush
			}
			return time.Duration(ms) * time.Millisecond
		}
	}
	return defaultFlush
}

func get(env lookupFunc, key string) string {
	value, _ := env(key)
	return strings.TrimSpace(value)
}

// first returns the first non-empty value among keys.
func first(env lookupFunc, keys ...string) string {
	for _, key := range keys {
		if value := get(env, key); value != "" {
			return value
		}
	}
	return ""
}
