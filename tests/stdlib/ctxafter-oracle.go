//go:build ignore

// Copyright 2014 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/context/context.go and x_test.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package main

import (
	"context"
	"fmt"
)

func report(value bool) {
	if value {
		fmt.Println(1)
	} else {
		fmt.Println(0)
	}
}

func main() {
	root := context.Background()
	for i := 0; i < 128; i++ {
		ctx, cancel := context.WithCancel(root)
		work := context.WithValue(ctx, 1, i)
		inactive := context.WithoutCancel(work)
		results := make(chan int, 8)
		unblock := make(chan int)
		buf := []byte{42}
		skip := context.AfterFunc(ctx, func() { results <- -1 })
		receive := context.AfterFunc(work, func() {
			results <- int(buf[0])
			<-unblock
			results <- i
		})
		drop := context.AfterFunc(inactive, func() { results <- -2 })
		report(skip())
		report(skip())
		cancel()
		report(receive())
		fmt.Println(<-results)
		report(receive())
		unblock <- 1
		fmt.Println(<-results)
		report(drop())
		late := context.AfterFunc(ctx, func() { results <- 7 })
		report(late())
		fmt.Println(<-results)
		dead, finish := context.WithTimeout(root, 0)
		expire := context.AfterFunc(dead, func() { results <- 8 })
		fmt.Println(<-results)
		report(expire())
		finish()
		fmt.Println(len(results))
	}
}
