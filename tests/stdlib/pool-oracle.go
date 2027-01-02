//go:build ignore

// Copyright 2013 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/sync/pool.go and pool_test.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package main

import (
	"fmt"
	"runtime"
	"runtime/debug"
	"sync"
)

func bytesOf(x any) []byte {
	if x == nil {
		return nil
	}
	return x.([]byte)
}

func fresh() []byte { return make([]byte, 0, 64) }

func main() {
	runtime.GOMAXPROCS(1)
	defer debug.SetGCPercent(debug.SetGCPercent(-1))
	var p sync.Pool
	p.Put(nil)
	z := bytesOf(p.Get())
	fmt.Println(len(z))
	fmt.Println(cap(z))
	p.New = func() any { return fresh() }
	for i := 0; i < 512; i++ {
		a := bytesOf(p.Get())
		fmt.Println(len(a))
		fmt.Println(cap(a))
		a = append(a, byte(i%251))
		p.Put(a)
		b := bytesOf(p.New())
		fmt.Println(len(b))
		fmt.Println(cap(b))
		c := bytesOf(p.Get())
		fmt.Println(len(c))
		fmt.Println(c[0])
	}
	p.New = func() any { return []byte{42} }
	for n := 1; n <= 64; n++ {
		for i := 0; i < n; i++ {
			p.Put([]byte{byte(i)})
		}
		sum := 0
		for i := 0; i < n; i++ {
			item := bytesOf(p.Get())
			sum += int(item[0])
		}
		fmt.Println(sum)
		next := bytesOf(p.Get())
		fmt.Println(next[0])
	}
	p.New = nil
	empty := bytesOf(p.Get())
	fmt.Println(cap(empty))
	parallel()
}

func parallel() {
	p := sync.Pool{New: func() any { return []byte{1} }}
	var group sync.WaitGroup
	for i := 0; i < 8; i++ {
		p.Put([]byte{0})
	}
	for i := 0; i < 8; i++ {
		group.Go(func() {
			for j := 0; j < 16; j++ {
				x := bytesOf(p.Get())
				x[0] = x[0] + 1
				p.Put(x)
			}
		})
	}
	group.Wait()
	sum := 0
	for i := 0; i < 8; i++ {
		x := bytesOf(p.Get())
		sum += int(x[0])
	}
	if sum != 128 {
		fmt.Println("handoff")
		return
	}
	v := bytesOf(p.Get())
	if v[0] != 1 {
		fmt.Println("fallback")
		return
	}
	p.Put(v)
	fmt.Println("ok")
}
