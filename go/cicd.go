package nospan

import (
	"slices"
	"strings"
	"sync"

	"go.opentelemetry.io/otel/attribute"
)

// ciProvider is one CI system of spec/cicd.md: detected when key holds
// one of values.
type ciProvider struct {
	name   string
	key    string
	values []string
	attrs  []ciAttr
}

// ciAttr is one attribute and its templates, tried in order.
type ciAttr struct {
	key       string
	templates []string
}

// ciProviders parses ciTable once, on first use.
var ciProviders = sync.OnceValue(func() []ciProvider {
	var providers []ciProvider
	for line := range strings.Lines(ciTable) {
		fields := strings.Fields(line)
		switch {
		case len(fields) > 3 && fields[0] == "provider":
			providers = append(providers, ciProvider{fields[1], fields[2], fields[3:], nil})
		case len(fields) > 1 && len(providers) > 0:
			last := &providers[len(providers)-1]
			last.attrs = append(last.attrs, ciAttr{fields[0], fields[1:]})
		}
	}
	return providers
})

// ciAttributes describes the CI system running this process, if any. Only
// called when telemetry is on; every value is scrubbed.
func ciAttributes(env lookupFunc) []attribute.KeyValue {
	for _, p := range ciProviders() {
		if p.detected(env) {
			return p.attributes(env)
		}
	}
	return nil
}

func (p ciProvider) detected(env lookupFunc) bool {
	value := strings.ToLower(get(env, p.key))
	return slices.Contains(p.values, value)
}

func (p ciProvider) attributes(env lookupFunc) []attribute.KeyValue {
	attrs := []attribute.KeyValue{attribute.String("nospan.ci.provider", p.name)}
	for _, a := range p.attrs {
		if value, ok := a.value(env); ok {
			attrs = append(attrs, attribute.String(a.key, Scrub(value)))
		}
	}
	return attrs
}
