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
	check := func(layout, value string) {
		fmt.Fprintln(&input, layout)
		fmt.Fprintln(&input, value)
		_, err := time.Parse(layout, value)
		if err == nil {
			fmt.Fprintln(&output, "ok")
			good++
			return
		}
		detail := err.(*time.ParseError)
		fmt.Fprintln(&output, detail.Layout)
		fmt.Fprintln(&output, detail.Value)
		fmt.Fprintln(&output, detail.LayoutElem)
		fmt.Fprintln(&output, detail.ValueElem)
		fmt.Fprintln(&output, detail.Message)
		fmt.Fprintln(&output, detail.Error())
		bad++
	}
	for _, year := range []int{0, 1, 4, 100, 400, 1600, 1700, 1900, 1969, 1999, 2000, 2004, 2023, 2024, 2100, 2400, 9999} {
		for month := 0; month <= 13; month++ {
			for day := 0; day <= 32; day++ {
				check(time.DateOnly, fmt.Sprintf("%04d-%02d-%02d", year, month, day))
			}
		}
		for day := 0; day <= 367; day++ {
			check("2006-002", fmt.Sprintf("%04d-%03d", year, day))
			check("2006 __2", fmt.Sprintf("%04d %3d", year, day))
		}
		for _, day := range []int{59, 60, 61, 62} {
			check("2006-01-02 002", fmt.Sprintf("%04d-03-01 %03d", year, day))
		}
	}
	for _, suffix := range []string{"", ".0", ",000", ".000000000", ",9", ".999999999"} {
		for _, mark := range []string{".", ","} {
			for i := 0; i <= 15; i++ {
				check("15:04:05"+suffix, "12:34:56"+mark+"123456789012345"[:i])
			}
		}
		check("15:04:05"+suffix, "12:34:56")
	}
	for _, layout := range []string{"-07", "-0700", "-07:00", "-070000", "-07:00:00", "Z07", "Z0700", "Z07:00", "Z070000", "Z07:00:00"} {
		for _, offset := range []string{"Z", "-08", "-07:30", "+0020", "+05:45", "+060102", "-07:00:15", "+00:00:00", "+23:59:59", "+24:00:00", "+24:60:60", "+25:00:00", "+00:61:00", "+00:00:61", "+XX:00", "-04:3", "-03:00:0", ""} {
			check("2006-01-02 "+layout, "2024-02-29 "+offset)
		}
	}
	for _, zone := range []string{"UTC", "GMT", "GMT+03", "GMT-11", "PST", "XYZ", "ChST", "MeST", "WITA", "XXXT", "XXXXT", "XXXXX", "-07", "+03", "Q", "XYZ123"} {
		check("2006-01-02 MST", "2020-03-01 "+zone)
	}
	check(time.RFC3339Nano, "2024-02-29T12:34:56.123Z")
	check(time.RFC3339Nano, "2024-02-29T12:34:56Z")
	check("Janet Monday _2006", "Janet Monday _2024")
	for _, layout := range []string{time.ANSIC, time.RubyDate, time.UnixDate, time.RFC3339Nano, time.RFC850, time.RFC822, time.RFC1123Z, time.Kitchen, time.StampNano, "2006-01-02 002 3:04pm MST", "prefix  _2 / January 2006", "2006 date ", "2006-1-2 15:4:5", "2006-002 01", "2006-002 02"} {
		stamp := time.Date(2024, time.February, 29, 21, 47, 53, 432123456, time.FixedZone("NPT", 20700))
		s := stamp.Format(layout)
		check(layout, s)
		for i := 0; i <= len(s); i++ {
			check(layout, s[:i])
			for _, extra := range []string{"x", " ", "0", "9", "\\", "\"", "한", "\t"} {
				check(layout, s[:i]+extra+s[i:])
				if i < len(s) {
					check(layout, s[:i]+extra+s[i+1:])
				}
			}
		}
	}
	check("2006-01-02 abc", "2024-02-29 abx")
	check("2006-002 02", "2024-060 27")
	check("2006-002 01", "2024-060 03")
	check("2006", "2024\"\\서울")
	check("", "")
	check("", "한")
	check("-07:00:00", "-25:61:78")
	check("-07:00", "?26:6x")
	const root = "target/stdlib-research/parseerror/"
	if os.WriteFile(root+"input.txt", input.Bytes(), 0600) != nil || os.WriteFile(root+"want.txt", output.Bytes(), 0600) != nil {
		panic("write")
	}
	fmt.Println(good+bad, "inputs", good, "accepted", bad, "rejected", output.Len(), "bytes")
}
