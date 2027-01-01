package nospan

import "regexp"

// The Rust library carries the same rules; spec/redaction-vectors.json holds
// the cases both must pass.
const (
	pemPattern        = `-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z ]*PRIVATE KEY-----`
	authSchemePattern = `(?i)\b(Bearer|Basic)\s+[A-Za-z0-9._~+/=\-]+`
	userinfoPattern   = `(?i)\b([a-z][a-z0-9+.\-]*://)[^/\s:@]+(?::[^/\s@]*)?@`
	queryKeyPattern   = `(?i)([?&](?:X-Amz-Signature|X-Amz-Credential|X-Amz-Security-Token|AWSAccessKeyId|Signature|sig|X-Goog-Signature|token|access_token|api_key|apikey|key|password|secret|code)=)[^&#\s]*`
	// sensitiveKey is the name part of an assignment with a sensitive name.
	sensitiveKey = `[A-Za-z0-9_\-]*?(?:PASSWORD|PASSWD|PASSPHRASE|SECRET|TOKEN|API[_\-]?KEY|PRIVATE[_\-]?KEY|CREDENTIALS?)[A-Za-z0-9_\-]*`
	// A key that starts a path segment (/tmp/x-secret: …) only counts
	// before '=', since "path: error" is how tools report file errors.
	assignmentPattern = `(?i)((?:(?:^|[^A-Za-z0-9_\-/\\])` + sensitiveKey + `\s*["']?\s*[=:]|[/\\]` + sensitiveKey + `\s*["']?\s*=)\s*)(?:"[^"]*"|'[^']*'|[^\s&"']+)`
	tokenShapePattern = `\b(?:(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|glpat-[A-Za-z0-9_\-]{20,}|xox[abprs]-[A-Za-z0-9\-]{10,}|sk-[A-Za-z0-9_\-]{20,}|(?:AKIA|ASIA)[A-Z0-9]{16}|eyJ[A-Za-z0-9_\-]+\.[A-Za-z0-9_\-]+\.[A-Za-z0-9_\-]+)`
	// homeUserPattern matches other users' home directories; the process's
	// own becomes ~ in status messages (statusMessage).
	homeUserPattern = `(^|[^A-Za-z0-9._\-])(/(?:home|Users)/)[^/\s:"',;()\[\]<>{}]+`
)

type rule struct {
	re          *regexp.Regexp
	replacement string
}

// rules apply in this order.
var rules = []rule{
	{regexp.MustCompile(pemPattern), "REDACTED"},
	{regexp.MustCompile(authSchemePattern), "${1} REDACTED"},
	{regexp.MustCompile(userinfoPattern), "${1}REDACTED:REDACTED@"},
	{regexp.MustCompile(queryKeyPattern), "${1}REDACTED"},
	{regexp.MustCompile(assignmentPattern), "${1}REDACTED"},
	{regexp.MustCompile(tokenShapePattern), "REDACTED"},
	{regexp.MustCompile(homeUserPattern), "${1}${2}USER"},
}

// Scrub replaces credentials in URLs, sensitive query values, name=value
// assignments with sensitive names, auth headers and well-known token shapes
// with REDACTED, and the user name in /home/<name> and /Users/<name> with
// USER.
func Scrub(text string) string {
	for _, r := range rules {
		text = r.re.ReplaceAllString(text, r.replacement)
	}
	return text
}
