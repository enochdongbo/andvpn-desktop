package main

import "testing"

func TestProfile(t *testing.T) {
	want := profile{Server: "vpn.example.com", Port: 5555, Hub: "HUB", Username: "u", Password: "a b"}
	for _, text := range []string{
		"declare root\n{\n\tstring Hostname vpn.example.com\n\tuint Port 5555\n\tstring HubName HUB\n\tstring Username u\n\tstring PlainPassword a b\n}",
		`string Hostname vpn.example.com\nuint Port 5555\nstring HubName HUB\nstring Username u\nstring PlainPassword a b`,
		`{"server":"vpn.example.com","port":5555,"hub":"HUB","username":"u","password":"a b"}`,
	} {
		if got, err := parseProfile(text); err != nil || got != want {
			t.Errorf("%q: got %+v, %v", text, got, err)
		}
	}
	got, err := parseProfile("string Hostname h\nstring Username u\nstring PlainPassword p")
	if err != nil || got.Port != 443 || got.Hub != "DEFAULT" {
		t.Errorf("defaults: %+v, %v", got, err)
	}
	for _, text := range []string{"", "{", "string Hostname h", "string Hostname h\nuint Port x\nstring Username u\nstring PlainPassword p"} {
		if _, err := parseProfile(text); err == nil {
			t.Errorf("%q was accepted", text)
		}
	}
}
