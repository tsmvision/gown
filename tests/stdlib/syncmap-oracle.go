//go:build ignore

// Copyright 2024 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/sync/map.go and map_test.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package main

import (
	"fmt"
	"sync"
)

func integer(v any) int {
	if v == nil {
		return 0
	}
	return v.(int)
}

func report(ok bool) {
	if ok {
		fmt.Println(1)
	} else {
		fmt.Println(0)
	}
}

func main() {
	var m sync.Map
	for i := 0; i < 2048; i++ {
		k := i*193%257 - 128
		v := i*43%4093 - 2046
		value, exists := m.LoadOrStore(k, v)
		fmt.Println(integer(value))
		report(exists)
		report(m.CompareAndSwap(k, v-1, i))
		report(m.CompareAndSwap(k, value, v))
		prior, stored := m.Swap(k+1, v-1)
		fmt.Println(integer(prior))
		report(stored)
		got, present := m.Load(k - 1)
		fmt.Println(integer(got))
		report(present)
		if i%3 == 0 {
			prev, found := m.LoadAndDelete(k - 2)
			fmt.Println(integer(prev))
			report(found)
		}
		if i%5 == 0 {
			m.Delete(k - 3)
		}
		report(m.CompareAndDelete(k, v+i%2))
		if i%64 == 63 {
			total := 0
			size := 0
			m.Range(func(key any, item any) bool {
				total += key.(int) * item.(int)
				size++
				return true
			})
			fmt.Println(total)
			fmt.Println(size)
		}
		if i%701 == 700 {
			m.Clear()
		}
	}
	parallel()
}

func parallel() {
	var group sync.WaitGroup
	var m sync.Map
	winners := make(chan int, 16)
	for i := 0; i < 8; i++ {
		group.Go(func() {
			actual, loaded := m.LoadOrStore(0, 0)
			if !loaded {
				winners <- 1
			}
			if actual.(int) < 0 {
				fmt.Println("negative")
			}
			for n := 0; n < 64; n++ {
				for {
					before, ok := m.Load(0)
					if !ok {
						fmt.Println("lost")
						return
					}
					if m.CompareAndSwap(0, before, before.(int)+1) {
						break
					}
				}
			}
			m.Store(i+1, i)
		})
	}
	group.Wait()
	total, ok := m.Load(0)
	if !ok || total != 512 || len(winners) != 1 {
		fmt.Println("race")
		return
	}
	for i := 0; i < 8; i++ {
		group.Go(func() {
			if m.CompareAndDelete(0, 512) {
				winners <- 2
			}
		})
	}
	group.Wait()
	if len(winners) != 2 || <-winners != 1 || <-winners != 2 {
		fmt.Println("delete")
		return
	}
	count := 0
	m.Range(func(k any, v any) bool {
		if v != k.(int)-1 {
			fmt.Println("value")
		}
		m.Range(func(key any, item any) bool {
			count++
			return true
		})
		m.Delete(k)
		return true
	})
	if count != 36 {
		fmt.Println("nested")
		return
	}
	fmt.Println("ok")
}
