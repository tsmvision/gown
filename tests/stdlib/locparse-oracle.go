//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/time/format_test.go.
// See src/slices/LICENSE and PATENTS.
package main

import (
	"bytes"
	"fmt"
	"os"
	"time"
)

func main() {
	var input, output bytes.Buffer
	good, bad := 0, 0
	locations := []*time.Location{time.UTC, time.Local, time.FixedZone("AST", 10800), time.FixedZone("AST", -14400), time.FixedZone("NPT", 20730), time.FixedZone("", 19800)}
	check := func(layout, value string) {
		fmt.Fprintln(&input, layout)
		fmt.Fprintln(&input, value)
		for _, loc := range locations {
			t, err := time.ParseInLocation(layout, value, loc)
			if err != nil {
				fmt.Fprintln(&output, "error")
				bad++
				continue
			}
			name, offset := t.Zone()
			label := t.Location().String()
			if t.Location() == time.Local {
				label = "Local"
			}
			fmt.Fprintln(&output, t.Unix())
			fmt.Fprintln(&output, t.Nanosecond())
			fmt.Fprintln(&output, label)
			fmt.Fprintln(&output, name)
			fmt.Fprintln(&output, offset)
			good++
		}
	}
	for _, date := range []string{"1999-12-31", "2000-02-29", "2013-02-01", "2024-02-29", "2024-03-10", "2024-03-31", "2024-07-05", "2024-10-27", "2024-11-03", "2025-02-29"} {
		for _, hr := range []int{0, 1, 2, 3, 4, 5, 11, 12, 23, 24} {
			wall := fmt.Sprintf("%s %02d:30:04.012345678", date, hr)
			check(time.DateTime, wall)
			for _, name := range []string{"UTC", "AST", "NPT", "EST", "EDT", "PST", "PDT", "CET", "CEST", "KST", "XYZ", "GMT-3", "Bad"} {
				check(time.DateTime+" MST", wall+" "+name)
			}
			for _, z := range []string{"+0000", "-0400", "-0500", "-0700", "-0800", "+0100", "+0200", "+0300", "+0530", "+0900", "+2500"} {
				check(time.DateTime+" -0700", wall+" "+z)
			}
			for _, z := range []string{"Z", "+05:45:30", "-03:30:10", "+00:00:00", "-00:00:01"} {
				check(time.DateTime+" Z07:00:00", wall+" "+z)
			}
			for _, z := range []string{"AST +0300", "AST -0400", "AST +0100", "CET +0100", "EST -0500", "XYZ +0000"} {
				check(time.DateTime+" MST -0700", wall+" "+z)
			}
		}
	}
	check("Jan 02 2006 MST", "Feb 01 2013 AST")
	for _, z := range []string{"Z", "+00:00", "-04:00", "+03:00", "+05:30"} {
		check(time.RFC3339Nano, "2024-01-02T03:04:05.006"+z)
	}
	const root = "target/stdlib-research/locparse/"
	if os.WriteFile(root+"input.txt", input.Bytes(), 0600) != nil || os.WriteFile(root+"want.txt", output.Bytes(), 0600) != nil {
		panic("write")
	}
	fmt.Println(good+bad, "inputs", good, "accepted", bad, "rejected", output.Len(), "bytes")
}
