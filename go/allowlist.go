package nospan

import "strings"

// WithAllowFlags marks flags whose values are safe to record, by name with
// or without dashes ("env", "--region"). When set on the command line,
// their values become nospan.cli.flag.<name>, passed through Scrub. Names
// that look sensitive (token, password, key, …) are refused silently; see
// ForceAllowFlag. Values are recorded only at CaptureAllowlist or above,
// which NOSPAN_CAPTURE can lower.
func WithAllowFlags(names ...string) Option {
	return func(c *config) {
		for _, name := range names {
			c.allow(name, false)
		}
	}
}

// ForceAllowFlag allowlists one flag even though its name looks sensitive.
//
// Unsafe: the value leaves the process, guarded only by the pattern
// scrubber. Use it only for flags like --token-ttl whose name matches the
// sensitive-name rules but whose value is not a secret.
func ForceAllowFlag(name string) Option {
	return func(c *config) { c.allow(name, true) }
}

func (c *config) allow(name string, force bool) {
	if key := flagKey(name); allowable(key, force) {
		c.allowed[key] = true
	}
}

func allowable(key string, force bool) bool {
	return key != "" && (force || !sensitiveName(key))
}

func flagKey(name string) string {
	return strings.TrimLeft(strings.TrimSpace(name), "-")
}
