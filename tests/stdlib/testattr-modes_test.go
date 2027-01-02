//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/testing/testing.go, cover.go and newcover.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package sample

import "testing"

func good(t testing.TB) {
	t.Attr("platform", "mac OS")
	t.Attr("π", "ok")
	t.Attr("name", "tab\there")
	t.Attr("", "")
}

func TestAttributes(t *testing.T) {
	good(t)
}

func TestMalformed(t *testing.T) {
	t.Attr("k ey", "value")
	t.Attr("k\tey", "value")
	t.Attr("k\rey", "value")
	t.Attr("k\ney", "value")
	t.Attr("key", "val\rue")
	t.Attr("key", "val\nue")
	t.Attr("k　ey", "value")
	t.Attr("π", "ok")
}
