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
	tracesURL    string // empty means off
	flushTimeout time.Duration
	capture      string
}

const defaultFlush = 2 * time.Second

func resolve(env lookupFunc) settings {
	return settings{
		tracesURL:    destination(env),
		flushTimeout: flushTimeout(env),
		capture:      get(env, "NOSPAN_CAPTURE"),
	}
}

func destination(env lookupFunc) string {
	if strings.EqualFold(get(env, "OTEL_SDK_DISABLED"), "true") {
		return ""
	}
	if exporter := get(env, "OTEL_TRACES_EXPORTER"); exporter != "" && !strings.EqualFold(exporter, "otlp") {
		return ""
	}
	if url := get(env, "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT"); url != "" {
		return url
	}
	if base := get(env, "OTEL_EXPORTER_OTLP_ENDPOINT"); base != "" {
		return strings.TrimRight(base, "/") + "/v1/traces"
	}
	return ""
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
