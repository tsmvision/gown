//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/testing/testing.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package main

import "testing"
import "fmt"

func fatal(t testing.TB) {
	t.Helper()
	t.Fatalf("sample=fatal %08b", 9)
	fmt.Println("unreachable")
}

func TestLog(t *testing.T) {
	t.Logf("sample=ok 100%%")
	t.Logf("sample=pad %04d", 8)
}

func TestSkip(t *testing.T) {
	t.Skipf("sample=absent %#x", 127)
	t.Fail()
}

func TestError(t *testing.T) {
	t.Logf("sample=before %+d", 4)
	t.Errorf("sample=error %d", -9)
	t.Logf("sample=after %v", 3)
}

func TestFatal(t *testing.T) {
	defer fmt.Println("cleanup")
	fatal(t)
	fmt.Println("unreachable")
}
