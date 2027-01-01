package nospan

import (
	"strings"
	"unicode/utf8"
)

// replaceBounded replaces every occurrence of needle in text with with,
// except where the byte just before or after it satisfies joins (it's part
// of a longer word). Scans left to right; replacements don't overlap.
func replaceBounded(text, needle, with string, joins func(byte) bool) string {
	if needle == "" {
		return text
	}
	var out strings.Builder
	kept, from := 0, 0
	for {
		i := strings.Index(text[from:], needle)
		if i < 0 {
			break
		}
		start, end := from+i, from+i+len(needle)
		if (start > 0 && joins(text[start-1])) || (end < len(text) && joins(text[end])) {
			_, size := utf8.DecodeRuneInString(text[start:])
			from = start + size
			continue
		}
		out.WriteString(text[kept:start])
		out.WriteString(with)
		kept, from = end, end
	}
	out.WriteString(text[kept:])
	return out.String()
}

func isASCIIAlnum(b byte) bool {
	return b >= '0' && b <= '9' || b >= 'a' && b <= 'z' || b >= 'A' && b <= 'Z'
}

func isPathWordByte(b byte) bool {
	return isASCIIAlnum(b) || b == '.' || b == '_' || b == '-'
}
