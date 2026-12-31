package nospan

import (
	"os"
	"regexp"
	"slices"
	"strings"
	"testing"
)

var (
	specCell   = regexp.MustCompile("`([^`]*)`")
	specRow    = regexp.MustCompile(`^\| ([^|]+) \| ([^|]+) \|( ([^|]+) \|)?$`)
	specHeader = regexp.MustCompile(`^## (.+)$`)
)

// specReader turns spec/cicd.md into the shape of ciProviders.
type specReader struct {
	providers []ciProvider
	byTitle   map[string]int
	section   string
}

func specTable(t *testing.T) []ciProvider {
	t.Helper()
	raw, err := os.ReadFile("../spec/cicd.md")
	if err != nil {
		t.Fatal(err)
	}
	r := specReader{byTitle: map[string]int{}}
	for line := range strings.Lines(string(raw)) {
		r.line(strings.TrimSpace(line))
	}
	return r.providers
}

// line reads a section title or a table row. Header and separator rows
// have no backticks where values go, so they are skipped.
func (r *specReader) line(line string) {
	if m := specHeader.FindStringSubmatch(line); m != nil {
		r.section = m[1]
		return
	}
	m := specRow.FindStringSubmatch(line)
	if m == nil || len(cells(m[2])) == 0 {
		return
	}
	if detect := cells(m[4]); r.section == "Detection" && len(detect) > 1 {
		r.byTitle[strings.TrimSpace(m[1])] = len(r.providers)
		r.providers = append(r.providers, ciProvider{cells(m[2])[0], detect[0], detect[1:], nil})
	} else if i, ok := r.byTitle[r.section]; ok {
		r.providers[i].attrs = append(r.providers[i].attrs, ciAttr{cells(m[1])[0], cells(m[2])})
	}
}

func cells(text string) []string {
	var out []string
	for _, m := range specCell.FindAllStringSubmatch(text, -1) {
		out = append(out, m[1])
	}
	return out
}

// TestCICDTableMatchesSpec keeps ciProviders and spec/cicd.md, which the
// Rust library implements too, identical.
func TestCICDTableMatchesSpec(t *testing.T) {
	spec := specTable(t)
	if len(spec) != len(ciProviders()) {
		t.Fatalf("spec has %d providers, code %d", len(spec), len(ciProviders()))
	}
	for i, want := range spec {
		got := ciProviders()[i]
		same := got.name == want.name && got.key == want.key && slices.Equal(got.values, want.values) &&
			slices.EqualFunc(got.attrs, want.attrs, func(a, b ciAttr) bool {
				return a.key == b.key && slices.Equal(a.templates, b.templates)
			})
		if !same {
			t.Errorf("provider %d:\n code %+v\n spec %+v", i, got, want)
		}
	}
}
