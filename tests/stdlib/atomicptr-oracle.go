//go:build ignore

// Copyright 2022 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/sync/atomic/type.go and atomic_test.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package main

import (
	"fmt"
	"sync/atomic"
	"unsafe"
)

func report(ok bool) {
	if ok {
		fmt.Println(1)
	} else {
		fmt.Println(0)
	}
}

func pair(v *atomic.Int64) (*atomic.Int64, bool) { return v, v != nil }

func trial(i int) {
	var a atomic.Int64
	var b atomic.Int64
	var p atomic.Pointer[atomic.Int64]
	var raw unsafe.Pointer
	a.Store(int64(i - 128))
	b.Store(int64(i - 128))
	_, empty := pair(p.Load())
	report(empty)
	report(p.CompareAndSwap(nil, &a))
	report(p.CompareAndSwap(&b, nil))
	held, full := pair(p.Load())
	report(full)
	fmt.Println(held.Load())
	p.Store(&b)
	fmt.Println(held.Add(2))
	old, existed := pair(p.Swap(&a))
	report(existed)
	fmt.Println(old.Load())
	report(p.CompareAndSwap(held, &b))
	report(p.CompareAndSwap(old, nil))
	report(p.CompareAndSwap(nil, nil))
	atomic.StorePointer(&raw, unsafe.Pointer(&a))
	x, found := pair((*atomic.Int64)(atomic.LoadPointer(&raw)))
	report(found)
	fmt.Println(x.Add(-4))
	report(atomic.CompareAndSwapPointer(&raw, unsafe.Pointer(&b), nil))
	report(atomic.CompareAndSwapPointer(&raw, unsafe.Pointer(x), unsafe.Pointer(&b)))
	y, had := pair((*atomic.Int64)(atomic.SwapPointer(&raw, nil)))
	report(had)
	fmt.Println(y.Add(7))
	_, no := pair((*atomic.Int64)(atomic.LoadPointer(&raw)))
	report(no)
	report(atomic.CompareAndSwapPointer(&raw, nil, unsafe.Pointer(&a)))
	atomic.StorePointer(&raw, nil)
	fmt.Println(a.Load())
	fmt.Println(b.Load())
}

func main() {
	for i := 0; i < 1024; i++ {
		trial(i)
	}
}
