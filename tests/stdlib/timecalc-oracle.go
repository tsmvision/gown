//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/time/time_test.go.
// See src/slices/LICENSE and PATENTS.
package main

import (
	"bufio"
	"fmt"
	"math"
	"os"
	"time"
)

var out = bufio.NewWriter(os.Stdout)

func show(v any) { fmt.Fprintln(out, v) }

func measure(d time.Duration) {
	show(int64(d.Abs()))
	show(d.Nanoseconds())
	show(d.Microseconds())
	show(d.Milliseconds())
	show(math.Float64bits(d.Seconds()))
	show(math.Float64bits(d.Minutes()))
	show(math.Float64bits(d.Hours()))
	for _, m := range []time.Duration{-9223372036854775808, -1, 0, 1, 2, 3, 7, 1000, 999999999, 1000000000, 60000000000, 3600000000000, 3000000000000000000, 5000000000000000000, 6917529027641081856, 9223372036854775807} {
		show(int64(d.Round(m)))
		show(int64(d.Truncate(m)))
	}
}

func main() {
	defer out.Flush()
	for _, d := range []time.Duration{-9223372036854775808, -9223372036854775807, -9000000000000000000, -8000000000000000000, -9007199254740993, -150000000000, -1001001, -3, -1, 0, 1, 3, 1001001, 150000000000, 9007199254740993, 6917529027641081855, 8000000000000000000, 9000000000000000000, 9223372036854775807} {
		measure(d)
		show(time.Month(d).String())
		show(time.Weekday(d).String())
	}
	for i := -32; i <= 32; i++ {
		show(time.Month(i).String())
		show(time.Weekday(i).String())
	}
	for i := int64(0); i < 2048; i++ {
		v := (i*4189723317991777 + 777777777) % 9223372036854775807
		measure(time.Duration(v))
		measure(time.Duration(-v))
	}
	for _, name := range []string{"", "UTC", "A\nB", "\\\"", "서울", "NPT", "\t"} {
		loc := time.FixedZone(name, 20700)
		for month := 1; month <= 12; month++ {
			stamp := time.Date(-4, time.Month(month), 28, 22, 7, 14, 9876500, loc)
			show(stamp.GoString())
			show(stamp.UTC().GoString())
		}
	}
	var zero time.Time
	show(zero.GoString())
	show(time.Unix(0, 0).GoString())
	show(time.Unix(1720401234, 56789).GoString())
}
