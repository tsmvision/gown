//go:build ignore

// Copyright 2011 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/sync/waitgroup.go and waitgroup_test.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package main

import (
	"fmt"
	"sync"
)

func main() {
	var arrive sync.WaitGroup
	var leave sync.WaitGroup
	for round := 0; round < 32; round++ {
		arrive.Add(16)
		leave.Add(16)
		exited := make(chan int, 16)
		for i := 0; i < 16; i++ {
			go func() {
				arrive.Done()
				leave.Wait()
				exited <- i + 1
			}()
		}
		arrive.Wait()
		for i := 0; i < 16; i++ {
			select {
			case <-exited:
				fmt.Println("early")
				return
			default:
			}
			leave.Done()
		}
		total := 0
		for i := 0; i < 16; i++ {
			total += <-exited
		}
		fmt.Println(total)
	}
	for i := 0; i < 128; i++ {
		arrive.Add(2)
		ch := make(chan int, 3)
		go func() { defer arrive.Done(); ch <- i }()
		go func() { ch <- 2; arrive.Done() }()
		arrive.Go(func() { ch <- 40 })
		arrive.Wait()
		fmt.Println(len(ch))
		fmt.Println(<-ch + <-ch + <-ch)
	}
	fmt.Println("ok")
}
