//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/time/time_test.go.
// See src/slices/LICENSE and PATENTS.
package main

import (
	"bufio"
	"bytes"
	"encoding/hex"
	"fmt"
	"os"
	"time"
)

var out = bufio.NewWriter(os.Stdout)

func show(x any) { fmt.Fprintln(out, x) }

func stamp(t time.Time) {
	show(t.Unix())
	show(t.Nanosecond())
	_, east := t.Zone()
	show(east)
}
func encode(t time.Time) {
	b, e := t.MarshalBinary()
	g, eg := t.GobEncode()
	a, ea := t.AppendBinary([]byte{1, 2})
	if e != nil {
		show(e)
		if ea == nil || eg == nil || !bytes.Equal(a, []byte{1, 2}) {
			panic("rejected binary")
		}
	} else {
		if ea != nil || eg != nil || !bytes.Equal(b, g) || !bytes.Equal(a[2:], b) {
			panic("binary")
		}
		show(hex.EncodeToString(b))
		var decoded, restored time.Time
		if decoded.UnmarshalBinary(b) != nil || restored.GobDecode(g) != nil || !restored.Equal(decoded) {
			panic("binary read")
		}
		stamp(decoded)
	}
	text, et := t.MarshalText()
	j, ej := t.MarshalJSON()
	p, ep := t.AppendText([]byte{3, 4})
	if et != nil {
		if ep == nil || ej == nil || len(p) != 0 {
			panic("rejected text")
		}
		show(et)
		show(ej)
		show(ep)
	} else {
		if ep != nil || ej != nil || !bytes.Equal(p[2:], text) {
			panic("text")
		}
		show(hex.EncodeToString(text))
		show(hex.EncodeToString(j))
		var decoded, restored time.Time
		if decoded.UnmarshalText(text) != nil || restored.UnmarshalJSON(j) != nil || !restored.Equal(decoded) {
			panic("text read")
		}
		stamp(decoded)
	}
}

func read(s string) {
	for _, mode := range []int{0, 1, 2} {
		dst := time.Date(2004, 3, 3, 1, 2, 3, 99, time.UTC)
		var err error
		switch mode {
		case 0:
			err = dst.UnmarshalText([]byte(s))
		case 1:
			err = dst.UnmarshalJSON([]byte(s))
		case 2:
			err = dst.UnmarshalJSON([]byte("\"" + s + "\""))
		}
		if err != nil {
			show("error")
		} else {
			show("ok")
		}
		stamp(dst)
	}
}
func main() {
	defer out.Flush()
	read("")
	read("x")
	read("null")
	read("{}")
	read("[]")
	read("0")
	read("\"\"")
	read("2000-01-01T1:12:34Z")
	read("2000-01-01T00:00:00,000Z")
	read("2000-01-01T00:00:00+24:00")
	read("2000-01-01T00:00:00+00:60")
	read("2000-01-01T00:00:00+123:45")
	read("2000-02-29T23:59:59.123456789123Z")
	read("1999-02-29T00:00:00Z")
	read("2024-11-03T01:05:00-04:00")
	read("2024-11-03T01:05:00-05:00")
	read("2024-03-31T01:05:00+05:45")
	read("2024-03-31T01:05:00")
	read("2024-03-31T01:05:60Z")
	read("0000-01-01T00:00:00Z")
	read("9999-12-31T23:59:59.999999999-23:59")
	read("1234-05-06T10:15:30Z+00:00")
	zones := []*time.Location{time.UTC, time.Local}
	for _, offset := range []int{-1966140, -1966139, -1966080, -86401, -86400, -86399, -19845, -14400, -121, -120, -119, -61, -60, -59, -30, -1, 0, 1, 45, 60, 120, 3600, 20730, 32400, 86399, 86400, 86401, 442800, 1966020, 1966079, 1966080} {
		zones = append(zones, time.FixedZone("Zone", offset))
	}
	for i := 0; i < 256; i++ {
		y := i*43 - 200
		if i < 4 {
			y = []int{0, 1, 9999, 10000}[i]
		}
		for _, z := range zones {
			encode(time.Date(y, time.Month(i%12+1), i%28+1, i%24, i%60, 59-i%60, i*31313137%1000000000, z))
		}
	}
}
