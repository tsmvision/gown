//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/testing/testing.go, cover.go and newcover.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package main

import (
	"flag"
	"fmt"
	"testing"
)

func report(ok bool) {
	if ok {
		fmt.Println(1)
	} else {
		fmt.Println(0)
	}
}

func main() {
	testing.Init()
	testing.Init()
	flag.Parse()
	report(testing.Testing())
	report(testing.Short())
	report(testing.Verbose())
	report(testing.CoverMode() == "")
	report(testing.Coverage() == 0.0)
	for i := 0; i < 512; i++ {
		var c testing.CoverBlock
		c.Line0 = uint32(i*4097 + 1)
		c.Line1 = c.Line0 + 123
		c.Col0 = uint16(i + 1)
		c.Col1 = uint16(65535 - i)
		c.Stmts = uint16(i * 47)
		fmt.Println(c.Line0)
		fmt.Println(c.Line1)
		fmt.Println(c.Col0)
		fmt.Println(c.Col1)
		fmt.Println(c.Stmts)
	}
}
