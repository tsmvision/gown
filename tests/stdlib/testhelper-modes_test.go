//go:build ignore

// Copyright 2017 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/testing/helperfuncs_test.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package sample

import "testing"

func leaf(t testing.TB, mark, fail bool) {
	if mark {
		t.Helper()
	}
	if fail {
		t.Error("signal")
	}
}

func mid(t *testing.T, mark bool) {
	if mark {
		t.Helper()
	}
	leaf(t, true, true)
}

func recurse(t testing.TB, n int) {
	t.Helper()
	t.Helper()
	if n == 0 {
		t.Error("signal")
		return
	}
	recurse(t, n-1)
}

func TestNested(t *testing.T) {
	mid(t, true)
}

func TestIntermediate(t *testing.T) {
	mid(t, false)
}

func TestUnmarked(t *testing.T) {
	leaf(t, false, true)
}

func TestRepeat(t *testing.T) {
	leaf(t, true, false)
	leaf(t, false, true)
}

func TestRecursive(t *testing.T) {
	recurse(t, 32)
}

func TestTop(t *testing.T) {
	t.Helper()
	t.Error("signal")
}

func TestReturn(t *testing.T) {
	leaf(t, true, false)
	t.Error("signal")
}
