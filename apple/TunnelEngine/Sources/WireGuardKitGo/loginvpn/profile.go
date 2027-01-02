package loginvpn

import (
	"errors"
	"strconv"
	"strings"
)

type login struct {
	server, username, password, hub string
	port                            int
}

var errProfile = errors.New("import a complete profile from your AndVPN account")

func lines(profile string) []string {
	if !strings.Contains(profile, "\n") {
		profile = strings.ReplaceAll(profile, `\n`, "\n")
	}
	return strings.Split(profile, "\n")
}

func (l login) check(port string) (login, error) {
	l.port = 443
	if port != "" {
		l.port, _ = strconv.Atoi(port)
	}
	if l.server == "" || l.username == "" || l.password == "" || l.port < 1 || l.port > 65535 {
		return login{}, errProfile
	}
	return l, nil
}

// openConnectLogin reads "server = ", "port = ", "user = " and "password = ".
func openConnectLogin(profile string) (login, error) {
	v := map[string]string{}
	for _, line := range lines(profile) {
		key, value, ok := strings.Cut(line, "=")
		if key = strings.TrimSpace(key); ok && !strings.HasPrefix(key, "#") {
			v[strings.ToLower(key)] = strings.TrimSpace(value)
		}
	}
	return login{server: v["server"], username: v["user"], password: v["password"]}.check(v["port"])
}

// softEtherLogin reads the "string Name value" lines of a .vpn file.
func softEtherLogin(profile string) (login, error) {
	v := map[string]string{"HubName": "DEFAULT"}
	for _, line := range lines(profile) {
		kind, rest, _ := strings.Cut(strings.TrimSpace(line), " ")
		name, value, ok := strings.Cut(strings.TrimSpace(rest), " ")
		if ok && (kind == "string" || kind == "uint") {
			v[name] = strings.TrimSpace(value)
		}
	}
	return login{
		server: v["Hostname"], username: v["Username"],
		password: v["PlainPassword"], hub: v["HubName"],
	}.check(v["Port"])
}
