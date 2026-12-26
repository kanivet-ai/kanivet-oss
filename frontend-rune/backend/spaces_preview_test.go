package main

import (
	"bytes"
	"encoding/base64"
	"testing"

	"github.com/gin-gonic/gin"
)

func TestSpacesReviewFileBytes(t *testing.T) {
	for _, test := range []struct{ header, kind string }{
		{"\x89PNG\r\n\x1a\n", "png"},
		{"\xff\xd8\xff", "jpeg"},
		{"GIF87a", "gif"},
		{"GIF89a", "gif"},
		{"RIFF\x00\x00\x00\x00WEBP", "webp"},
	} {
		buf := []byte(test.header + "\x00payload")
		out := gin.H{}
		reviewFileBytes(buf, true, out)
		want := "data:image/" + test.kind + ";base64," + base64.StdEncoding.EncodeToString(buf)
		if out["image"] != want || len(out) != 1 {
			t.Fatalf("%s preview mismatch", test.kind)
		}
		out = gin.H{}
		reviewFileBytes(buf, false, out)
		if out["notice"] != "Binary file or unsupported encoding" || len(out) != 1 {
			t.Fatalf("%s diff was treated as a preview", test.kind)
		}
	}
	text := []byte("<svg>plain source</svg>")
	out := gin.H{}
	reviewFileBytes(text, true, out)
	if out["text"] != string(text) || len(out) != 1 {
		t.Fatal("SVG must be source text")
	}
	large := bytes.Repeat([]byte("X"), (5<<20)+1)
	for _, n := range []int{1500000, 1500001} {
		out = gin.H{}
		reviewFileBytes(large[:n], true, out)
		if (out["text"] != nil) != (n == 1500000) {
			t.Fatal("wrong text limit")
		}
	}
	copy(large, "GIF89a")
	for _, n := range []int{5 << 20, (5 << 20) + 1} {
		out = gin.H{}
		reviewFileBytes(large[:n], true, out)
		if (out["image"] != nil) != (n == 5<<20) {
			t.Fatal("wrong image limit")
		}
	}
}
