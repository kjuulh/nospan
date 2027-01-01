package nospan

import (
	"net"
	"net/http"
	"time"
)

// connectTimeout bounds reaching the collector: DNS resolution plus TCP
// connect, and separately the TLS handshake. An unreachable collector
// then adds at most about this much to a CLI's exit, while a reachable
// but slow one still gets the whole flush deadline for the request. A
// constant, not a setting; the Rust library uses the same value.
const connectTimeout = 100 * time.Millisecond

// networkTransport is what every OTLP/HTTP exporter sends through: a
// clone of http.DefaultTransport (so proxy settings apply) with the short
// connect budget. A custom http.Client makes the exporters skip their own
// TLS setup, so the OTEL_EXPORTER_OTLP_*CERTIFICATE / *CLIENT_KEY files
// are loaded here.
func networkTransport(env lookupFunc, sig signal) http.RoundTripper {
	t := http.DefaultTransport.(*http.Transport).Clone()
	dialer := &net.Dialer{Timeout: connectTimeout, KeepAlive: 30 * time.Second}
	t.DialContext = dialer.DialContext
	t.TLSHandshakeTimeout = connectTimeout
	if cfg := tlsFromEnv(env, sig); cfg != nil {
		t.TLSClientConfig = cfg
	}
	return t
}

// httpClient is the exporter's client for d: spool-only, network only,
// or network with the spool catching failed batches (spill).
func httpClient(s settings, d dest, sig signal, sp *spool) *http.Client {
	switch {
	case d.url == "":
		return &http.Client{Transport: &spoolTransport{spool: sp, signal: sig}}
	case d.spool == "":
		return &http.Client{Transport: networkTransport(s.env, sig)}
	default:
		return &http.Client{Transport: &spoolTransport{spool: sp, signal: sig, next: networkTransport(s.env, sig)}}
	}
}
