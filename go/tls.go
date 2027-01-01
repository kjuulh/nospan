package nospan

import (
	"crypto/tls"
	"crypto/x509"
	"os"
)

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
