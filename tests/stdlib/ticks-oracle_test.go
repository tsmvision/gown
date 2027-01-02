//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/time/tick_test.go and sleep_test.go.
// See src/slices/LICENSE and PATENTS.
package clock_test

import (
	"bufio"
	"fmt"
	"os"
	"testing"
	"testing/synctest"
	"time"
)

func TestTicks(t *testing.T) {
	f, err := os.Create("target/stdlib-research/ticks/want.txt")
	if err != nil {
		t.Fatal(err)
	}
	defer f.Close()
	out := bufio.NewWriter(f)
	defer out.Flush()
	synctest.Test(t, func(t *testing.T) {
		start := time.Now()
		c := time.Tick(7)
		d := time.Tick(19)
		single := time.After(133)
		for i := 0; i < 2048; i++ {
			time.Sleep(time.Duration(i * 47 % 113))
			for _, ch := range []<-chan time.Time{c, d, single, time.Tick(0), time.Tick(-1)} {
				select {
				case stamp := <-ch:
					fmt.Fprintln(out, int64(stamp.Sub(start)))
				default:
					fmt.Fprintln(out, -1)
				}
				select {
				case <-ch:
					t.Fatal("backlog")
				default:
				}
				if len(ch) != 0 || cap(ch) != 0 {
					t.Fatal("visible queue")
				}
			}
		}
	})
}
