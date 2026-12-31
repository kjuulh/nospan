package nospan

import (
	"crypto/tls"
	"crypto/x509"
	"net/http"
	"os"
)

// spillTransport is the network transport under the spill RoundTripper. A
// custom http.Client makes the exporters skip their own TLS setup, so the
// OTEL_EXPORTER_OTLP_*CERTIFICATE / *CLIENT_KEY files are loaded here.
func spillTransport(env lookupFunc, sig signal) http.RoundTripper {
	t := http.DefaultTransport.(*http.Transport).Clone()
	if cfg := tlsFromEnv(env, sig); cfg != nil {
		t.TLSClientConfig = cfg
	}
	return t
}

func tlsFromEnv(env lookupFunc, sig signal) *tls.Config {
	ca, cert := otlpSetting(env, sig, "CERTIFICATE"), otlpSetting(env, sig, "CLIENT_CERTIFICATE")
	if ca == "" && cert == "" {
		return nil
	}
	return &tls.Config{
		MinVersion:   tls.VersionTLS12,
		RootCAs:      rootCAs(ca),
		Certificates: clientCerts(cert, otlpSetting(env, sig, "CLIENT_KEY")),
	}
}

// otlpSetting reads OTEL_EXPORTER_OTLP_<SIGNAL>_<name>, else the generic one.
func otlpSetting(env lookupFunc, sig signal, name string) string {
	return first(env, "OTEL_EXPORTER_OTLP_"+sig.upper+"_"+name, "OTEL_EXPORTER_OTLP_"+name)
}

// rootCAs is nil (system roots) when the file can't be read.
func rootCAs(path string) *x509.CertPool {
	pem, err := os.ReadFile(path)
	if err != nil {
		return nil
	}
	pool := x509.NewCertPool()
	if !pool.AppendCertsFromPEM(pem) {
		return nil
	}
	return pool
}

func clientCerts(cert, key string) []tls.Certificate {
	pair, err := tls.LoadX509KeyPair(cert, key)
	if err != nil {
		return nil
	}
	return []tls.Certificate{pair}
}

// httpClient picks the exporter's client for d: nil keeps the exporter's
// own (network only), otherwise spool-only or spill.
func httpClient(s settings, d dest, sig signal, sp *spool) *http.Client {
	switch {
	case d.spool == "":
		return nil
	case d.url == "":
		return &http.Client{Transport: &spoolTransport{spool: sp, signal: sig}}
	default:
		return &http.Client{Transport: &spoolTransport{spool: sp, signal: sig, next: spillTransport(s.env, sig)}}
	}
}
