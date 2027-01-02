//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/time/zoneinfo_test.go.
// See src/slices/LICENSE and PATENTS.
package main

import (
	"archive/zip"
	"bufio"
	"fmt"
	"io"
	"os"
	"time"
)

var out = bufio.NewWriter(os.Stdout)

func show(t time.Time) {
	name, off := t.Zone()
	fmt.Fprintln(out, name)
	fmt.Fprintln(out, off)
	if t.IsDST() {
		fmt.Fprintln(out, 1)
	} else {
		fmt.Fprintln(out, 0)
	}
	fmt.Fprintln(out, t.Format("2006-01-02 15:04:05 -07:00:00"))
}
func main() {
	defer out.Flush()
	z, err := zip.OpenReader("src/time/tzdata/zoneinfo.zip")
	if err != nil {
		panic(err)
	}
	defer z.Close()
	names, err := os.Create("target/stdlib-research/locationdata/names.txt")
	if err != nil {
		panic(err)
	}
	defer names.Close()
	for _, f := range z.File {
		r, err := f.Open()
		if err != nil {
			panic(err)
		}
		b, err := io.ReadAll(r)
		if err != nil {
			panic(err)
		}
		r.Close()
		loc, err := time.LoadLocationFromTZData(f.Name, b)
		if err != nil {
			panic(err)
		}
		if f.Name == "UTC" {
			loc = time.UTC
		}
		fmt.Fprintln(names, f.Name)
		fmt.Fprintln(out, loc.String())
		for _, s := range []int64{-3471292800, -2208988800, -946771200, 0, 600000001, 1104537600, 1268560800, 1710054000, 1725148800, 1730613600, 2082758399, 2147483648, 2250000000, 4102444800, 4120000000, 13569465600} {
			t := time.Unix(s, 9876).In(loc)
			show(t)
		}
		for _, m := range []time.Month{time.January, time.March, time.July, time.October} {
			stamp := time.Date(2024, m, 15, 12, 34, 56, 123, loc)
			fmt.Fprintln(out, stamp.Unix())
			fmt.Fprintln(out, stamp.GoString())
			fmt.Fprintln(out, stamp.AddDate(0, 6, 0).Unix())
		}
	}
}
