//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/testing/testing.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package main

import "testing"
import "fmt"

func stop(t testing.TB, skip bool) {
	t.Helper()
	defer fmt.Println("inner")
	if skip {
		t.Skip("optional")
	}
	t.Fatal("signal")
	fmt.Println("unreachable")
}

func relay(t *testing.T, skip bool) {
	t.Helper()
	defer fmt.Println("outer")
	stop(t, skip)
	fmt.Println("unreachable")
}

func TestSkip(t *testing.T) {
	defer fmt.Println("test")
	relay(t, true)
	t.Fail()
}

func TestNow(t *testing.T) {
	t.SkipNow()
	t.Fail()
}

func TestFatal(t *testing.T) {
	defer fmt.Println("test")
	relay(t, false)
	fmt.Println("unreachable")
}

func TestFailNow(t *testing.T) {
	t.Log("buffered")
	t.FailNow()
	fmt.Println("unreachable")
}

func TestBoth(t *testing.T) {
	t.Error("first")
	t.Skip("second")
	fmt.Println("unreachable")
}

func TestLater(t *testing.T) {
	if t.Skipped() || t.Failed() {
		t.Fail()
	}
	t.Log("last")
}
