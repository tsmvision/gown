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

func show(x any) { fmt.Fprintln(out, x) }

func stamp(t time.Time) {
	show(t.Unix())
	show(t.Nanosecond())
	show(t.Format("2006-01-02 15:04:05.000000000 -07:00:00"))
	z := t.Location()
	if z == time.Local {
		show("Local")
	} else {
		show(z.String())
	}
}

func main() {
	defer out.Flush()
	fixed := time.FixedZone("Fixed", 20730)
	for i := 0; i < 2048; i++ {
		y := 2000 + i%36
		m := i*7%39 - 13
		d := i*37%64 - 15
		h := i*17%71 - 35
		sec := i*29%199 - 90
		ns := i*177777779%6600000000 - 2800000000
		t := time.Date(y, time.Month(m), d, h, -sec, sec, ns, time.Local)
		stamp(t)
		stamp(t.AddDate(i%11-5, 2-m, d))
		stamp(t.In(fixed))
		u := time.Date(y, time.Month(m), d, h, -sec, sec, ns, time.UTC)
		stamp(u)
		stamp(u.AddDate(-1, 2, -3))
		v := time.Date(y, time.Month(m), d, h, -sec, sec, ns, fixed)
		stamp(v.AddDate(3, -1, 1))
	}
	for h := 0; h < 5; h++ {
		stamp(time.Date(2024, time.March, 10, h, 30, 0, 0, time.Local))
		stamp(time.Date(2024, time.November, 3, h, 30, 0, 0, time.Local))
	}
}
