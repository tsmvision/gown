//go:build ignore

// Copyright 2014 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/context/context.go and x_test.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package clock_test

import (
	"bufio"
	"context"
	"fmt"
	"os"
	"testing"
	"testing/synctest"
	"time"
)

func TestDeadlines(t *testing.T) {
	f, err := os.Create("target/stdlib-research/ctxdeadline/want.txt")
	if err != nil {
		t.Fatal(err)
	}
	defer f.Close()
	out := bufio.NewWriter(f)
	defer out.Flush()
	synctest.Test(t, func(t *testing.T) {
		advance := func(n int) { time.Sleep(time.Duration(n)); synctest.Wait() }
		status := func(ctx context.Context) {
			if ctx.Err() == nil {
				fmt.Fprintln(out, 0)
			} else if ctx.Err() == context.Canceled {
				fmt.Fprintln(out, 1)
			} else {
				fmt.Fprintln(out, 2)
			}
		}

		root := context.TODO()
		for i := 0; i < 512; i++ {
			first := i*17%43 + 1
			second := i*7%61 + 1
			start := time.Now()
			at := start.Add(time.Duration(first))
			parent, cancel := context.WithDeadline(root, at)
			wrapper := context.WithValue(parent, 1, i)
			child, stop := context.WithTimeout(wrapper, time.Duration(second))
			d, ok := child.Deadline()
			if !ok {
				fmt.Fprintln(out, "missing")
			}
			fmt.Fprintln(out, d.Sub(start).Nanoseconds())
			wait := first
			if second < first {
				wait = second
			}
			advance(wait - 1)
			status(child)
			if i%5 == 0 {
				stop()
			}
			advance(1)
			status(parent)
			status(child)
			cancel()
			stop()
			status(child)
			retained, found := child.Deadline()
			if !found {
				fmt.Fprintln(out, "lost")
			}
			fmt.Fprintln(out, retained.Sub(start).Nanoseconds())
		}
	})
}
