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

func TestTimers(t *testing.T) {
	f, err := os.Create("target/stdlib-research/timers/want.txt")
	if err != nil {
		t.Fatal(err)
	}
	defer f.Close()
	out := bufio.NewWriter(f)
	defer out.Flush()
	synctest.Test(t, func(t *testing.T) {
		origin := time.Now()
		timer := time.NewTimer(7)
		ticker := time.NewTicker(13)
		defer timer.Stop()
		defer ticker.Stop()
		once, repeat := timer.C, ticker.C
		status := func(active bool) {
			if active {
				fmt.Fprintln(out, 1)
			} else {
				fmt.Fprintln(out, 0)
			}
		}
		for i := 0; i < 4096; i++ {
			time.Sleep(time.Duration(i * 29 % 73))
			switch i % 9 {
			case 0, 4:
				status(timer.Reset(time.Duration(i*19%61 - 7)))
			case 1:
				status(timer.Stop())
				ticker.Stop()
			case 2:
				status(timer.Stop())
				ticker.Reset(time.Duration(i*17%11 + 1))
			case 3, 6:
				status(timer.Reset(0))
				ticker.Reset(17)
			case 5:
				ticker.Stop()
			case 7:
				status(timer.Reset(51))
			}
			if timer.C != once || ticker.C != repeat {
				t.Fatal("changed channel")
			}
			for _, ch := range []<-chan time.Time{once, repeat} {
				select {
				case stamp := <-ch:
					fmt.Fprintln(out, int64(stamp.Sub(origin)))
				default:
					fmt.Fprintln(out, -1)
				}
				select {
				case <-ch:
					t.Fatal("backlog")
				default:
				}
			}
		}
	})
}
