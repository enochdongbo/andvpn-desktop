package main

import (
	"encoding/pem"
	"maps"
	"testing"
)

func TestIKEv2Profile(t *testing.T) {
	plist := `<?xml version="1.0"?><plist><dict>
<key>AuthName</key>
<string>dev-1</string>
<key>AuthPassword</key>
<string>a&amp;b</string>
<key>LocalIdentifier</key>
<string>dev-1</string>
<key>RemoteAddress</key>
<string>vpn.example.com</string>
<key>RemoteIdentifier</key>
<string>vpn.example.com</string>
</dict></plist>`
	want := map[string]string{
		"gateway": "vpn.example.com", "server-id": "vpn.example.com",
		"user": "dev-1", "password": "a&b", "local-id": "dev-1",
	}
	signed := string(pem.EncodeToMemory(&pem.Block{Type: "PKCS7", Bytes: []byte("\x30\x80" + plist + "\x00\x00")}))
	for _, text := range []string{
		plist, signed,
		`{"server":"vpn.example.com","username":"dev-1","password":"a&b"}`,
	} {
		got, err := parseLogin("ikev2", text)
		if err != nil || got.protocol != "ikev2" || !maps.Equal(got.options, want) {
			t.Errorf("%.40q: %+v, %v", text, got, err)
		}
	}
	got, err := parseLogin("ikev2", `<key>RemoteAddress</key><string>h</string>
<key>LocalIdentifier</key><string>me</string><key>SharedSecret</key><string>s</string>`)
	if err != nil || got.options["psk"] != "s" || got.options["user"] != "" {
		t.Errorf("shared secret: %+v, %v", got, err)
	}
	for _, text := range []string{"", "{", `{"server":"h"}`, "<key>AuthName</key><string>u</string>"} {
		if _, err := parseLogin("ikev2", text); err == nil {
			t.Errorf("%q was accepted", text)
		}
	}
}
