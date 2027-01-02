//go:build ignore

// Copyright 2014 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/context/context.go and x_test.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package main

import (
	"context"
	"errors"
	"fmt"
	"time"
)

func describe(c context.Context, a error, b error) {
	why := context.Cause(c)
	if c.Err() == nil {
		fmt.Println(0)
	} else if c.Err() == context.Canceled {
		fmt.Println(1)
	} else {
		fmt.Println(2)
	}
	if why == nil {
		fmt.Println(0)
	} else if errors.Is(why, a) {
		fmt.Println(3)
	} else if errors.Is(why, b) {
		fmt.Println(4)
	} else if why == context.Canceled {
		fmt.Println(1)
	} else {
		fmt.Println(2)
	}
}

func main() {
	a := errors.New("first")
	b := errors.New("second")
	wrapped := fmt.Errorf("detail: %w", b)
	root := context.Background()
	for i := 0; i < 256; i++ {
		p, cancel := context.WithCancelCause(root)
		child, stop := context.WithCancelCause(p)
		leaf, finish := context.WithCancel(child)
		x := context.WithValue(leaf, 3, i)
		describe(leaf, a, b)
		switch i % 4 {
		case 0:
			cancel(a)
			stop(wrapped)
		case 1:
			stop(wrapped)
			cancel(a)
		case 2:
			cancel(nil)
			stop(b)
		case 3:
			stop(nil)
			cancel(a)
		}
		describe(x, a, b)
		describe(child, a, b)
		describe(p, a, b)
		detached := context.WithoutCancel(x)
		describe(detached, a, b)
		finish()
		manual, end := context.WithTimeoutCause(detached, time.Hour, a)
		end()
		describe(manual, a, b)
		dead, abort := context.WithTimeoutCause(detached, 0, wrapped)
		abort()
		describe(dead, a, b)
		late, closeLate := context.WithTimeoutCause(x, -1, b)
		closeLate()
		describe(late, a, b)
		now := time.Now()
		immediate, closeNow := context.WithDeadlineCause(detached, now, nil)
		closeNow()
		describe(immediate, a, b)
	}
}
