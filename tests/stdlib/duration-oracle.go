//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/time/time_test.go.
// See src/slices/LICENSE and PATENTS.
package main

import (
	"bytes"
	"fmt"
	"os"
	"strings"
	"time"
)

func main() {
	var input, output bytes.Buffer
	good, bad := 0, 0
	check := func(text string) {
		fmt.Fprintln(&input, text)
		d, err := time.ParseDuration(text)
		if err != nil {
			bad++
			fmt.Fprintln(&output, "error")
			return
		}
		good++
		fmt.Fprintln(&output, int64(d))
		fmt.Fprintln(&output, d.String())
	}
	for _, text := range []string{
		"0s",
		"1ns",
		"1.1µs",
		"2.2ms",
		"3.3s",
		"4m5s",
		"4m5.001s",
		"5h6m7.001s",
		"8m0.000000001s",
		"2562047h47m16.854775807s",
		"-2562047h47m16.854775808s",
		"0",
		"5s",
		"30s",
		"1478s",
		"-5s",
		"+5s",
		"-0",
		"+0",
		"5.0s",
		"5.6s",
		"5.s",
		".5s",
		"1.0s",
		"1.00s",
		"1.004s",
		"1.0040s",
		"100.00100s",
		"10ns",
		"11us",
		"12µs",
		"12μs",
		"13ms",
		"14s",
		"15m",
		"16h",
		"3h30m",
		"10.5s4m",
		"-2m3.4s",
		"1h2m3s4ms5us6ns",
		"39h9m14.425s",
		"52763797000ns",
		"0.3333333333333333333h",
		"9007199254740993ns",
		"9223372036854775807ns",
		"9223372036854775.807us",
		"9223372036s854ms775us807ns",
		"-9223372036854775808ns",
		"-9223372036854775.808us",
		"-9223372036s854ms775us808ns",
		"-9223372036854775808ns",
		"-2562047h47m16.854775808s",
		"0.100000000000000000000h",
		"0.830103483285477580700h",
		"",
		"3",
		"-",
		"s",
		".",
		"-.",
		".s",
		"+.s",
		"1d",
		"�",
		"� hello � world",
		"9223372036854775810ns",
		"9223372036854775808ns",
		"-9223372036854775809ns",
		"9223372036854776us",
		"3000000h",
		"9223372036854775.808us",
		"9223372036854ms775us808ns",
	} {
		check(text)
	}
	for _, sign := range []string{"", "-", "+"} {
		for _, unit := range []string{"ns", "us", "µs", "μs", "ms", "s", "m", "h", "d", ""} {
			for _, v := range []string{"0", "00", "1.", "0.0", ".8", "0.01", "1.99999999999999999999", "1234.0001", "0." + strings.Repeat("0", 400) + "1", "0." + strings.Repeat("9", 500), "1.2.3", "9223372036854775807", "9223372036854775808", "18446744073709551615"} {
				check(sign + v + unit)
			}
		}
	}
	for i := int64(-10000); i <= 10000; i++ {
		check(time.Duration(i * 922334783912301).String())
		check(fmt.Sprintf("%d.%011dh", i, i*i*173))
	}
	const root = "target/stdlib-research/duration/"
	if os.WriteFile(root+"input.txt", input.Bytes(), 0600) != nil || os.WriteFile(root+"want.txt", output.Bytes(), 0600) != nil {
		panic("write")
	}
	fmt.Println(good+bad, "durations", good, "accepted", bad, "rejected", output.Len(), "bytes")
}
