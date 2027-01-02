//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/testing/testing.go, cover.go and newcover.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package sample

import "testing"

func report(t testing.TB) {
	t.Log("event start")
	t.Log(t.Name())
}

func bad(t testing.TB) {
	t.Log("event before")
	t.Error("event failure")
	if t.Failed() {
		t.Log("event after")
	}
}

func TestQuiet(t *testing.T) {
	report(t)
	if !(!t.Failed()) {
		t.Fail()
	}
	if !(t.Name() == "TestQuiet") {
		t.Fail()
	}
}

func TestFailure(t *testing.T) {
	report(t)
	if !(t.Name() == "TestFailure") {
		t.Fail()
	}
	bad(t)
	t.Fail()
}
