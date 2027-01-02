//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/time/time_test.go.
// See src/slices/LICENSE and PATENTS.
package main

import (
	"bufio"
	"fmt"
	"os"
	"time"
)

var out = bufio.NewWriter(os.Stdout)

func show(t time.Time) {
	_, offset := t.Zone()
	fmt.Fprintln(out, offset)
	if t.IsDST() {
		fmt.Fprintln(out, 1)
	} else {
		fmt.Fprintln(out, 0)
	}
}
func main() {
	defer out.Flush()
	for sec := int64(946684800); sec < 2082758400; sec += 43200 {
		show(time.Unix(sec, 0))
	}
	for _, sec := range []int64{1268560800, 1289120400, 1710054000, 1730613600, 1711846800, 1729990800, 1712415600, 1728142200} {
		t := time.Unix(sec, 0)
		show(t.Add(-time.Nanosecond))
		show(t)
		show(t.Add(time.Nanosecond))
		show(t.UTC())
		show(t.In(time.FixedZone("PDT", -25200)))
	}
}
