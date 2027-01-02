//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/time/sleep_test.go.
// See src/slices/LICENSE and PATENTS.
package main

import (
	"fmt"
	"time"
)

func status(b bool) {
	if b {
		fmt.Println(1)
	} else {
		fmt.Println(0)
	}
}

func main() {
	done := make(chan int)
	timer := time.AfterFunc(time.Hour, func() { done <- 17 })
	for i := 0; i < 256; i++ {
		status(timer.C == nil)
		status(timer.Reset(2 * time.Hour))
		status(timer.Stop())
		status(timer.Stop())
		status(timer.Reset(-1))
		fmt.Println(<-done)
		status(timer.Stop())
		status(timer.Reset(0))
		fmt.Println(<-done)
		status(timer.Reset(time.Hour))
	}
	status(timer.Stop())
}
