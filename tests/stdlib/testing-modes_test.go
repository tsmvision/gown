//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/testing/testing.go, cover.go and newcover.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package checks

import (
	"fmt"
	"testing"
)

func TestModes(t *testing.T) {
	testing.Init()
	if !(testing.Testing()) {
		t.Fail()
	}
	if !(testing.CoverMode() == "") {
		t.Fail()
	}
	if !(testing.Coverage() == 0.0) {
		t.Fail()
	}
	if testing.Short() {
		fmt.Println("mode short")
	} else {
		fmt.Println("mode full")
	}
	if testing.Verbose() {
		fmt.Println("mode verbose")
	} else {
		fmt.Println("mode quiet")
	}
}
