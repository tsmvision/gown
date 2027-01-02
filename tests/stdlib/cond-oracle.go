//go:build ignore

// Copyright 2011 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/sync/cond.go and cond_test.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package main

import (
	"fmt"
	"sync"
)

func main() {
	var m sync.Mutex
	c := sync.NewCond(&m)
	var group sync.WaitGroup
	ready := make(chan int, 8)
	awake := make(chan int, 8)
	for round := 0; round < 32; round++ {
		c.Signal()
		c.Broadcast()
		for i := 0; i < 8; i++ {
			group.Go(func() {
				c.L.Lock()
				ready <- 1
				c.Wait()
				if m.TryLock() {
					fmt.Println("missing lock")
				}
				awake <- i
				c.L.Unlock()
			})
			<-ready
			m.Lock()
			m.Unlock()
		}
		fmt.Println(len(awake))
		for j := 0; j < 4; j++ {
			m.Lock()
			c.Signal()
			fmt.Println(len(awake))
			m.Unlock()
			fmt.Println(<-awake)
		}
		c.Broadcast()
		group.Wait()
		fmt.Println(len(awake))
		sum := 0
		for j := 0; j < 4; j++ {
			sum += <-awake
		}
		fmt.Println(sum)
	}
	var rw sync.RWMutex
	reader := rw.RLocker()
	all := sync.NewCond(reader)
	for i := 0; i < 64; i++ {
		group.Go(func() {
			all.L.Lock()
			ready <- 1
			all.Wait()
			if rw.TryLock() {
				fmt.Println("missing reader")
			}
			all.L.Unlock()
		})
		<-ready
		rw.Lock()
		all.Signal()
		rw.Unlock()
		group.Wait()
		if rw.TryLock() {
			fmt.Println(i)
			rw.Unlock()
		}
	}
}
