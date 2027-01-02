//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/sync/once.go and once_test.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package main

import (
	"fmt"
	"sync"
)

func add(n *int) { *n += 21 }

func unexpected() { fmt.Println("again") }

func apply(o *sync.Once, init func()) {
	o.Do(init)
}

func initialize(o *sync.Once, n *int) {
	o.Do(func() {
		*n += 21
		defer add(n)
	})
}

func main() {
	for round := 0; round < 256; round++ {
		var once sync.Once
		count := round
		initialize(&once, &count)
		once.Do(func() { count += 100 })
		apply(&once, unexpected)
		fmt.Println(count)
		var second sync.Once
		for j := 0; j < 10; j++ {
			second.Do(func() {
				count++
				if j == 0 {
					return
				}
				count += 100
			})
		}
		fmt.Println(count)
	}
	for round := 0; round < 64; round++ {
		var once sync.Once
		var group sync.WaitGroup
		results := make(chan int, 10)
		finished := make(chan int)
		for j := 0; j < 10; j++ {
			group.Go(func() {
				once.Do(func() {
					defer close(finished)
					results <- round
				})
				select {
				case <-finished:
				default:
					fmt.Println("early")
				}
			})
		}
		group.Wait()
		fmt.Println(len(results))
		fmt.Println(<-results)
		once.Do(unexpected)
	}
}
