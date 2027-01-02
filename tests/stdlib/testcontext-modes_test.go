//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/testing/testing.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package main

import "testing"
import "fmt"

func observe(t testing.TB) {
	ctx := t.Context()
	other := t.Context()
	if ctx.Err() == nil && ctx.Done() == other.Done() {
		fmt.Println("active")
	}
	t.Cleanup(func() {
		<-ctx.Done()
		if ctx.Err() != nil && other.Err() != nil {
			fmt.Println("canceled")
		}
	})
}

func TestPass(t *testing.T) {
	observe(t)
	defer fmt.Println("defer")
}

func TestFail(t *testing.T) {
	observe(t)
	defer fmt.Println("defer")
	t.FailNow()
}

func TestSkip(t *testing.T) {
	observe(t)
	defer fmt.Println("defer")
	t.SkipNow()
}

func TestLater(t *testing.T) {
	observe(t)
	defer fmt.Println("defer")
}
