package loginvpn

import "testing"

func TestProfiles(t *testing.T) {
	oc, err := openConnectLogin("# user = no\nserver = vpn.example\nport = 8443\nuser = device-1\npassword = a=b c\n")
	if err != nil || oc != (login{"vpn.example", "device-1", "a=b c", "", 8443}) {
		t.Fatalf("OpenConnect: %+v %v", oc, err)
	}
	vpn := "declare root\n{\n string Hostname vpn.example\n uint Port 5555\n string HubName DEFAULT\n" +
		" string Username device-1\n string PlainPassword secret one\n}\n# Password: no\n"
	se, err := softEtherLogin(vpn)
	if err != nil || se != (login{"vpn.example", "device-1", "secret one", "DEFAULT", 5555}) {
		t.Fatalf("SoftEther: %+v %v", se, err)
	}
	for _, bad := range []string{"", "server = x\nuser = y", "server = x\nuser = y\npassword = z\nport = 0"} {
		if _, err := openConnectLogin(bad); err == nil {
			t.Errorf("accepted %q", bad)
		}
	}
	if _, err := Start(Config{Protocol: "OPENVPN", Profile: "tls-crypt-v2 x"}); err == nil {
		t.Error("accepted a profile whose security setting is not supported")
	}
}
