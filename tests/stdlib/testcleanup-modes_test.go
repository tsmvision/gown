//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/testing/testing.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package main

import "testing"
import "fmt"

func first() { fmt.Println("first") }

func register(t testing.TB) {
	t.Cleanup(first)
	t.Cleanup(func() { fmt.Println("second") })
}

func TestPass(t *testing.T) {
	defer fmt.Println("defer")
	register(t)
	t.Cleanup(func() { fmt.Println("third") })
	fmt.Println("body")
}

func TestFail(t *testing.T) {
	register(t)
	defer fmt.Println("defer")
	t.FailNow()
	fmt.Println("unreachable")
}

func TestSkip(t *testing.T) {
	defer fmt.Println("defer")
	register(t)
	t.SkipNow()
	fmt.Println("unreachable")
}

func TestLater(t *testing.T) {
	fmt.Println("later")
}
