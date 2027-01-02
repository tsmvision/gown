//go:build ignore

// Copyright 2022 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/sync/oncefunc.go and oncefunc_test.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package main

import (
	"fmt"
	"sync"
)

func status() (int, error) { return 42, nil }

func main() {
	for i := 0; i < 128; i++ {
		events := make(chan int, 12)
		fire := sync.OnceFunc(func() { events <- 1 })
		value := sync.OnceValue(func() int { events <- 2; return i + 42 })
		pair := sync.OnceValues(func() (int, int) { events <- 3; return i, i + 1 })
		check := sync.OnceValues(status)
		alias := value
		sum := 0
		for j := 0; j < 10; j++ {
			fire()
			x, y := pair()
			v, err := check()
			if err != nil {
				fmt.Println("error")
				return
			}
			sum += x + y + v + alias() + value()
		}
		fmt.Println(sum)
		fmt.Println(len(events))
		fmt.Println(<-events)
		fmt.Println(<-events)
		fmt.Println(<-events)
	}
	for i := 0; i < 64; i++ {
		var group sync.WaitGroup
		ch := make(chan int, 10)
		calls := make(chan int, 10)
		done := make(chan int)
		ready := i%2 == 0
		load := sync.OnceValue(func() bool {
			defer close(done)
			calls <- 1
			return ready
		})
		for j := 0; j < 10; j++ {
			group.Go(func() {
				if load() != ready {
					fmt.Println("wrong")
				}
				select {
				case <-done:
				default:
					fmt.Println("early")
				}
				ch <- 1
			})
		}
		group.Wait()
		fmt.Println(len(calls))
		fmt.Println(len(ch))
	}
}
