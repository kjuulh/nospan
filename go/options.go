package nospan

type config struct {
	serviceName    string
	serviceVersion string
	capture        Capture
}

// Option configures Start.
type Option func(*config)

func newConfig(opts []Option) config {
	cfg := config{serviceName: executableName(), capture: CaptureNames}
	for _, opt := range opts {
		opt(&cfg)
	}
	return cfg
}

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
