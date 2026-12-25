package main

import (
	"fmt"
	"strings"
)

// login is how one connection type signs in: the library's protocol name and
// its options.
type login struct {
	protocol string
	options  map[string]string
}

func parseLogin(kind, text string) (login, error) {
	switch kind {
	case "softether":
		return softEtherLogin(unfold(text))
	case "ikev2":
		return ikev2Login(unfold(text))
	}
	return login{}, fmt.Errorf("unknown connection type %q", kind)
}

// unfold restores a profile that arrived as one line with written-out breaks.
func unfold(text string) string {
	text = strings.TrimSpace(text)
	if !strings.Contains(text, "\n") && !strings.HasPrefix(text, "{") {
		text = strings.ReplaceAll(text, `\n`, "\n")
	}
	return text
}
