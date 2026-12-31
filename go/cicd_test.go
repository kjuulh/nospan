package nospan

import (
	"context"
	"testing"

	"go.opentelemetry.io/otel/attribute"
)

func attrMap(attrs []attribute.KeyValue) map[string]string {
	out := map[string]string{}
	for _, kv := range attrs {
		out[string(kv.Key)] = kv.Value.AsString()
	}
	return out
}

func TestGitHubActionsMapping(t *testing.T) {
	got := attrMap(ciAttributes(envOf(map[string]string{
		"GITHUB_ACTIONS": "true", "GITHUB_WORKFLOW": "CI", "GITHUB_RUN_ID": "42",
		"GITHUB_SERVER_URL": "https://github.com", "GITHUB_REPOSITORY": "o/r",
		"GITHUB_REF_NAME": "7/merge", "GITHUB_HEAD_REF": "feature", "GITHUB_TOKEN": "secret",
	})))
	want := map[string]string{
		"nospan.ci.provider":         "github_actions",
		"cicd.pipeline.name":         "CI",
		"cicd.pipeline.run.id":       "42",
		"cicd.pipeline.run.url.full": "https://github.com/o/r/actions/runs/42",
		"vcs.provider.name":          "github",
		"vcs.repository.url.full":    "https://github.com/o/r",
		"vcs.ref.head.name":          "feature",
	}
	if len(got) != len(want) {
		t.Errorf("got %v", got)
	}
	for key, value := range want {
		if got[key] != value {
			t.Errorf("%s: got %q, want %q", key, got[key], value)
		}
	}
}

func TestTemplateFallbackAndScrubbing(t *testing.T) {
	got := attrMap(ciAttributes(envOf(map[string]string{
		"GITLAB_CI": "TRUE", "CI_PROJECT_PATH": "g/p", "CI_COMMIT_REF_NAME": "main",
		"CI_PROJECT_URL":    "https://u:pw@gitlab.example.com/g/p",
		"CI_REPOSITORY_URL": "https://gitlab-ci-token:x@gitlab.example.com/g/p.git",
	})))
	if got["cicd.pipeline.name"] != "g/p" || got["vcs.ref.head.name"] != "main" {
		t.Errorf("fallback templates: %v", got)
	}
	if got["vcs.repository.url.full"] != "https://REDACTED:REDACTED@gitlab.example.com/g/p" {
		t.Errorf("not scrubbed: %q", got["vcs.repository.url.full"])
	}
}

func TestDetectionOrder(t *testing.T) {
	for env, want := range map[string]string{
		"woodpecker": "woodpecker", "true": "generic", "1": "generic", "false": "", "": "",
	} {
		got := attrMap(ciAttributes(envOf(map[string]string{"CI": env})))
		if got["nospan.ci.provider"] != want || (want == "generic" && len(got) != 1) {
			t.Errorf("CI=%q: got %v", env, got)
		}
	}
	both := envOf(map[string]string{"CI": "true", "BUILDKITE": "true", "BUILDKITE_JOB_ID": "j"})
	if got := attrMap(ciAttributes(both)); got["nospan.ci.provider"] != "buildkite" || got["cicd.pipeline.task.run.id"] != "j" {
		t.Errorf("buildkite before generic: %v", got)
	}
}

func TestRootSpanCarriesCIAttributes(t *testing.T) {
	c := startCollector(t)
	t.Setenv("GITHUB_ACTIONS", "")
	t.Setenv("GITLAB_CI", "")
	t.Setenv("CI", "woodpecker")
	t.Setenv("CI_STEP_NAME", "go")
	_, tel := Start(context.Background())
	tel.Finish(0)
	s := c.spans()[0]
	if attr(s.Attributes, "cicd.pipeline.task.name").GetStringValue() != "go" {
		t.Errorf("attributes %v", s.Attributes)
	}
}
