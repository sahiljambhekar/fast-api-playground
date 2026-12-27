package main

import (
	"encoding/json"
	"strings"
	"testing"
	"time"
)

func TestFormatMs(t *testing.T) {
	if got := formatMs(0); got != "0.00ms" {
		t.Fatalf("got %q, want 0.00ms", got)
	}
	if got := formatMs(50 * time.Microsecond); got != "0.05ms" {
		t.Fatalf("got %q, want 0.05ms", got)
	}
	if got := formatMs(1234 * time.Microsecond); got != "1.23ms" {
		t.Fatalf("got %q, want 1.23ms", got)
	}
}

func TestParseNum(t *testing.T) {
	cases := []struct {
		in   string
		want int64
	}{
		{"", 1},
		{"5", 5},
		{"0", 1},
		{"-2", 1},
		{"abc", 1},
	}
	for _, tc := range cases {
		if got := parseNum(tc.in); got != tc.want {
			t.Fatalf("parseNum(%q) = %d, want %d", tc.in, got, tc.want)
		}
	}
}

func TestRootReplyJSON(t *testing.T) {
	b, err := json.Marshal(RootReply{
		Greeting: "Hello,there",
		Msg:      "Welcome to the Random City Generator",
		TimeStr:  "123",
	})
	if err != nil {
		t.Fatalf("marshal failed: %v", err)
	}
	s := string(b)
	if !strings.Contains(s, `"greeting":"Hello,there"`) || !strings.Contains(s, `"time_str":"123"`) {
		t.Fatalf("unexpected json: %s", s)
	}
}
