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

func main() {
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	show := func(v any) { fmt.Fprintln(out, v) }
	stamp := func(t time.Time) { show(t.Unix()); show(t.Nanosecond()) }
	for _, v := range []int64{-9223372036854775808, -9223372036854775807, -62135596800000001, -1000001, -1001, -1, 0, 1, 999, 1000001, 9223372036854775807} {
		a, b := time.UnixMilli(v), time.UnixMicro(v)
		stamp(a)
		stamp(b)
		show(a.UnixMilli())
		show(b.UnixMicro())
		show(a.Compare(b))
		show(int64(a.Sub(b)))
		show(int64(b.Sub(a)))
	}
	for i := int64(0); i < 2048; i++ {
		sec := (i*98174323999)%386800000000 - 101340000000
		ns := (i*10000007)%2000000000 - 1000000000
		t := time.Unix(sec, ns).UTC()
		y, w := t.ISOWeek()
		show(t.YearDay())
		show(y)
		show(w)
		show(t.UnixMilli())
		show(t.UnixMicro())
		for _, d := range []time.Duration{-1, 0, 1, 3, 7, 1000, 999999999, 1000000000, 1234567891, 3600000000000, 86400000000000, 8812793384913, 9223372036854775807} {
			stamp(t.Truncate(d))
			stamp(t.Round(d))
			u := t.Add(d)
			show(t.Compare(u))
			show(int64(t.Sub(u)))
			show(int64(u.Sub(t)))
		}
	}
}
