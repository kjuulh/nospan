package nospan

import "strings"

// dest is where one signal goes. Both empty means the signal is off. Both
// set means network export with the spool catching failed batches, unless
// grpc is set: OTLP/gRPC export has no spill (spool-only always writes
// OTLP/HTTP bodies).
type dest struct {
	url   string
	spool string
	grpc  bool
}

// dest returns where sig goes.
func (s settings) dest(sig signal) dest {
	switch sig {
	case signalLogs:
		return s.logs
	case signalMetrics:
		return s.metrics
	default:
		return s.traces
	}
}

func (d dest) enabled() bool { return d.url != "" || d.spool != "" }

// endpoint is the URL handed to the exporter. Spool-only exporters never
// dial it; .invalid is reserved and never resolves.
func (d dest) endpoint(sig signal) string {
	if d.url != "" {
		return d.url
	}
	return "http://spool.invalid/v1/" + sig.name
}

// destination applies §3.2 to one signal: the SDK switch, the
// OTEL_<SIGNAL>_EXPORTER choice, then the signal endpoint, the generic
// endpoint and the spool.
func destination(env lookupFunc, sig signal, spool string) dest {
	if !signalOn(env, sig) {
		return dest{}
	}
	url := signalURL(env, sig)
	return dest{url: url, spool: spool, grpc: url != "" && grpcProtocol(env, sig)}
}

func signalOn(env lookupFunc, sig signal) bool {
	if strings.EqualFold(get(env, "OTEL_SDK_DISABLED"), "true") {
		return false
	}
	exporter := get(env, "OTEL_"+sig.upper+"_EXPORTER")
	return exporter == "" || strings.EqualFold(exporter, "otlp")
}

// signalURL uses the signal endpoint as-is, or the generic one plus
// /v1/<signal>.
func signalURL(env lookupFunc, sig signal) string {
	if url := get(env, "OTEL_EXPORTER_OTLP_"+sig.upper+"_ENDPOINT"); url != "" {
		return url
	}
	if base := get(env, "OTEL_EXPORTER_OTLP_ENDPOINT"); base != "" {
		return strings.TrimRight(base, "/") + "/v1/" + sig.name
	}
	return ""
}
