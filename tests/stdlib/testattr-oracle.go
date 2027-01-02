//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/testing/testing.go, cover.go and newcover.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package main

import (
	"fmt"
	"strconv"
	"strings"
	"unicode"
)

// The validation from go1.27.5 src/testing/testing.go, with the
// rejection printed separately from the test runner's own summary.
func trial(key, value string) {
	if strings.ContainsFunc(key, unicode.IsSpace) {
		fmt.Println("disallowed whitespace in attribute key " + strconv.Quote(key))
		fmt.Println(1)
	} else if strings.ContainsAny(value, "\r\n") {
		fmt.Println("disallowed newline in attribute value " + strconv.Quote(value))
		fmt.Println(1)
	} else {
		fmt.Println(0)
	}
}

func codepoint(i int) string { return string(rune(i)) }

func main() {
	for i := 1; i < 256; i++ {
		s := "k" + codepoint(i) + "ey"
		trial(s, "v")
		trial("k", s)
	}
	for i := 8191; i <= 8288; i++ {
		s := "π" + codepoint(i)
		trial(s, "v")
	}
	trial(" ", "v")
	trial("　", "v")
	trial("a", "b\rc")
	trial("a", "b\nc")
	trial("a b", "b\nc")
}
