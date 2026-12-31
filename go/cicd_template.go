package nospan

import "os"

// value expands the first template whose variables are all set.
func (a ciAttr) value(env lookupFunc) (string, bool) {
	for _, template := range a.templates {
		if value, ok := expand(template, env); ok {
			return value, true
		}
	}
	return "", false
}

// expand replaces ${VAR}; ok is false if any VAR is unset or empty.
func expand(template string, env lookupFunc) (string, bool) {
	ok := true
	value := os.Expand(template, func(key string) string {
		v := get(env, key)
		ok = ok && v != ""
		return v
	})
	return value, ok
}
