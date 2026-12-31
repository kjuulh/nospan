package nospan

type config struct {
	serviceName    string
	serviceVersion string
	capture        Capture
	captureSet     bool
	allowed        map[string]bool
	metrics        bool
}

// Option configures Start.
type Option func(*config)

func newConfig(opts []Option) config {
	cfg := config{serviceName: executableName(), capture: CaptureNames, allowed: map[string]bool{}}
	for _, opt := range opts {
		opt(&cfg)
	}
	return cfg
}

// ceiling is the most the code allows. Allowlisted flags raise the default
// to CaptureAllowlist; an explicit WithCapture always wins.
func (c config) ceiling() Capture {
	if !c.captureSet && len(c.allowed) > 0 {
		return CaptureAllowlist
	}
	return c.capture
}

// WithService sets service.name (unless OTEL_SERVICE_NAME or
// OTEL_RESOURCE_ATTRIBUTES sets it) and service.version.
func WithService(name, version string) Option {
	return func(c *config) {
		c.serviceName, c.serviceVersion = name, version
	}
}

// WithCapture sets the most this tool allows to be recorded. Defaults to
// CaptureNames, or CaptureAllowlist when WithAllowFlags names a flag.
func WithCapture(capture Capture) Option {
	return func(c *config) { c.capture, c.captureSet = capture, true }
}

// WithMetrics opts in to nospan.command.duration and
// nospan.command.invocations, collected once at Finish with delta
// temporality. Off by default: span metrics from the collector usually
// serve better.
func WithMetrics() Option {
	return func(c *config) { c.metrics = true }
}
