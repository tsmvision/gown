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

func step(t testing.TB, level, markAt int, failure bool) {
	if level%3 == markAt {
		t.Helper()
	}
	if level > 0 {
		step(t, level-1, markAt, failure)
	} else if failure {
		t.Fail()
	}
}

func report(ok bool) {
	if ok {
		fmt.Println(1)
	} else {
		fmt.Println(0)
	}
}

func trial(i int) {
	var t testing.T
	step(&t, i%55, i%4, i%5 == 0)
	report(t.Failed())
	step(&t, i%12, 0, i%2 == 0)
	report(t.Failed())
}

func main() {
	for i := 0; i < 512; i++ {
		trial(i)
	}
}
