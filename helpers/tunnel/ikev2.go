package main

import (
	"encoding/base64"
	"encoding/json"
	"encoding/pem"
	"errors"
	"html"
	"regexp"
	"strings"
)

var errIKEv2Profile = errors.New("import a complete IKEv2 profile from your AndVPN account")

var plistString = regexp.MustCompile(`<key>([^<]+)</key>\s*<string>([^<]*)</string>`)

// ikev2Login reads the Apple .mobileconfig the AndVPN site makes for IKEv2, or
// JSON {server,username,password,psk}. A profile with a username and password
// has the server prove itself by certificate; one with only a shared secret
// uses that.
func ikev2Login(text string) (login, error) {
	values := map[string]string{}
	if strings.HasPrefix(text, "{") {
		var v struct{ Server, Username, Password, PSK string }
		if err := json.Unmarshal([]byte(text), &v); err != nil {
			return login{}, errIKEv2Profile
		}
		values = map[string]string{
			"RemoteAddress": v.Server, "AuthName": v.Username,
			"AuthPassword": v.Password, "SharedSecret": v.PSK,
		}
	} else {
		// The site may sign the profile, which wraps the XML in PKCS#7.
		if block, _ := pem.Decode([]byte(text)); block != nil {
			text = string(block.Bytes)
		} else if raw, err := base64.StdEncoding.DecodeString(text); err == nil {
			text = string(raw)
		}
		for _, m := range plistString.FindAllStringSubmatch(text, -1) {
			values[m[1]] = strings.TrimSpace(html.UnescapeString(m[2]))
		}
	}

	server := values["RemoteAddress"]
	serverID := values["RemoteIdentifier"]
	if serverID == "" {
		serverID = server
	}
	options := map[string]string{"gateway": server, "server-id": serverID}
	user, password := values["AuthName"], values["AuthPassword"]
	identity := values["LocalIdentifier"]
	switch {
	case user != "" && password != "":
		options["user"], options["password"] = user, password
		if identity == "" {
			identity = user
		}
	case values["SharedSecret"] != "":
		options["psk"] = values["SharedSecret"]
	default:
		return login{}, errIKEv2Profile
	}
	if server == "" || identity == "" {
		return login{}, errIKEv2Profile
	}
	options["local-id"] = identity
	return login{protocol: "ikev2", options: options}, nil
}
