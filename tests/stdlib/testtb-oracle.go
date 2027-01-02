//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/testing/testing.go, cover.go and newcover.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package main

import (
	"fmt"
	"testing"
)

func report(yes bool) {
	if yes {
		fmt.Println(1)
	} else {
		fmt.Println(0)
	}
}

func evaluate(t testing.TB, fail bool) {
	report(t.Name() == "")
	report(t.Failed())
	if fail {
		t.Fail()
	}
	report(t.Failed())
	t.Fail()
	report(t.Failed())
}

func trial(i int) {
	var t testing.T
	evaluate(&t, i%2 == 0)
	report(t.Failed())
}

func main() {
	for i := 0; i < 512; i++ {
		trial(i)
	}
}
