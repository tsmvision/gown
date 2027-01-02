//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/time/zoneinfo_test.go.
// See src/slices/LICENSE and PATENTS.
package main

import (
	"archive/zip"
	"bufio"
	"encoding/binary"
	"fmt"
	"io"
	"os"
	"time"
)

var out = bufio.NewWriter(os.Stdout)

func show(t time.Time) {
	start, end := t.ZoneBounds()
	for _, edge := range []time.Time{start, end} {
		if edge.IsZero() {
			fmt.Fprintln(out, "open")
		} else {
			if edge.Nanosecond() != 0 || edge.Location() != t.Location() {
				panic("bad edge")
			}
			fmt.Fprintln(out, edge.Unix())
		}
	}
}

func main() {
	defer out.Flush()
	z, err := zip.OpenReader("src/time/tzdata/zoneinfo.zip")
	if err != nil {
		panic(err)
	}
	defer z.Close()
	in, err := os.Create("target/stdlib-research/zonebounds/input.txt")
	if err != nil {
		panic(err)
	}
	defer in.Close()
	samples := 0
	for _, f := range z.File {
		r, err := f.Open()
		if err != nil {
			panic(err)
		}
		data, err := io.ReadAll(r)
		if err != nil {
			panic(err)
		}
		r.Close()
		loc, err := time.LoadLocationFromTZData(f.Name, data)
		if err != nil {
			panic(err)
		}
		if f.Name == "UTC" {
			loc = time.UTC
		}
		fmt.Fprintln(in, f.Name)
		// Read every explicit transition directly out of the 64-bit TZif block.
		counts := func(i int) int { return int(binary.BigEndian.Uint32(data[i:])) }
		h := 44 + counts(20) + counts(24) + 8*counts(28) + 5*counts(32) + 6*counts(36) + counts(40)
		n := counts(h + 32)
		for i := 0; i < n; i++ {
			sec := int64(binary.BigEndian.Uint64(data[h+44+i*8:]))
			fmt.Fprintln(in, sec)
			for _, ns := range []int64{-1, 0, 1} {
				show(time.Unix(sec, ns).In(loc))
			}
			samples += 3
		}
		fmt.Fprintln(in, "end")
		for _, sec := range []int64{-3471292800, -2208988800, -946771200, 0, 600000001, 1104537600, 1268560800, 1710054000, 1725148800, 1730613600, 2082758399, 2147483648, 2250000000, 4102444800, 4120000000, 13569465600} {
			show(time.Unix(sec, 0).In(loc))
			samples++
		}
	}
	fmt.Fprintln(os.Stderr, samples, "instants")
}
