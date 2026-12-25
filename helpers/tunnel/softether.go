package main

import (
	"encoding/json"
	"errors"
	"strconv"
	"strings"
)

// softEtherLogin signs in through the server's SSTP mode.
func softEtherLogin(text string) (login, error) {
	p, err := parseProfile(text)
	if err != nil {
		return login{}, err
	}
	return login{protocol: "sstp", options: map[string]string{
		"server": p.Server, "port": strconv.Itoa(p.Port),
		"user": p.Username + "@" + p.Hub, "password": p.Password,
	}}, nil
}

// profile is what signing in to the SoftEther server needs.
type profile struct {
	Server   string `json:"server"`
	Port     int    `json:"port"`
	Hub      string `json:"hub"`
	Username string `json:"username"`
	Password string `json:"password"`
}

var errProfile = errors.New("import a complete SoftEther profile from your AndVPN account")

// parseProfile reads the "string Name value" lines of a .vpn file, or the same
// values as JSON.
func parseProfile(text string) (profile, error) {
	text = strings.TrimSpace(text)
	var p profile
	if strings.HasPrefix(text, "{") {
		if err := json.Unmarshal([]byte(text), &p); err != nil {
			return profile{}, errProfile
		}
	} else {
		// Some profiles arrive as one line with written-out line breaks.
		if !strings.Contains(text, "\n") {
			text = strings.ReplaceAll(text, `\n`, "\n")
		}
		values := map[string]string{}
		for _, line := range strings.Split(text, "\n") {
			kind, rest, _ := strings.Cut(strings.TrimSpace(line), " ")
			name, value, ok := strings.Cut(strings.TrimSpace(rest), " ")
			if ok && (kind == "string" || kind == "uint") {
				values[name] = strings.TrimSpace(value)
			}
		}
		p = profile{
			Server: values["Hostname"], Hub: values["HubName"],
			Username: values["Username"], Password: values["PlainPassword"],
		}
		if port := values["Port"]; port != "" {
			n, err := strconv.Atoi(port)
			if err != nil {
				return profile{}, errProfile
			}
			p.Port = n
		}
	}
	if p.Port == 0 {
		p.Port = 443
	}
	if p.Hub == "" {
		p.Hub = "DEFAULT"
	}
	if p.Server == "" || p.Username == "" || p.Password == "" || p.Port < 1 || p.Port > 65535 {
		return profile{}, errProfile
	}
	return p, nil
}
