//go:build ignore

// Copyright 2022 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/sync/atomic/type.go and atomic_test.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package main

import (
	"fmt"
	"sync/atomic"
)

func report(ok bool) {
	if ok {
		fmt.Println(1)
	} else {
		fmt.Println(0)
	}
}

func main() {
	var flag atomic.Bool
	var count atomic.Int32
	var signed atomic.Int64
	var mask atomic.Uint32
	var wide atomic.Uint64
	var addr atomic.Uintptr
	var a int32
	var b int64
	var c uint32
	var d uint64
	var p uintptr
	for i := 0; i < 512; i++ {
		next := i%3 == 0
		report(flag.Swap(next))
		report(flag.CompareAndSwap(i%2 == 0, true))
		report(flag.Load())
		flag.Store(i%5 == 0)
		s := int32(i*1777 - 699999)
		t := int64(i*658239373 - 457997)
		u := uint32(i * 3010307)
		v := uint64(i * 212847334567)
		w := uintptr(i * 7000000001)
		count.Store(2147483647)
		fmt.Println(count.Add(s))
		fmt.Println(count.And(s))
		fmt.Println(count.Or(7))
		fmt.Println(count.Swap(s))
		report(count.CompareAndSwap(0, 1))
		report(count.CompareAndSwap(s, 42))
		fmt.Println(count.Load())
		atomic.StoreInt32(&a, 2147483647)
		fmt.Println(atomic.AddInt32(&a, s))
		fmt.Println(atomic.AndInt32(&a, s))
		fmt.Println(atomic.OrInt32(&a, 7))
		fmt.Println(atomic.SwapInt32(&a, s))
		report(atomic.CompareAndSwapInt32(&a, 0, 1))
		report(atomic.CompareAndSwapInt32(&a, s, 42))
		fmt.Println(atomic.LoadInt32(&a))
		signed.Store(9223372036854775807)
		fmt.Println(signed.Add(t))
		fmt.Println(signed.And(t))
		fmt.Println(signed.Or(7))
		fmt.Println(signed.Swap(t))
		report(signed.CompareAndSwap(0, 1))
		report(signed.CompareAndSwap(t, 42))
		fmt.Println(signed.Load())
		atomic.StoreInt64(&b, 9223372036854775807)
		fmt.Println(atomic.AddInt64(&b, t))
		fmt.Println(atomic.AndInt64(&b, t))
		fmt.Println(atomic.OrInt64(&b, 7))
		fmt.Println(atomic.SwapInt64(&b, t))
		report(atomic.CompareAndSwapInt64(&b, 0, 1))
		report(atomic.CompareAndSwapInt64(&b, t, 42))
		fmt.Println(atomic.LoadInt64(&b))
		mask.Store(4294967295)
		fmt.Println(mask.Add(u))
		fmt.Println(mask.And(u))
		fmt.Println(mask.Or(7))
		fmt.Println(mask.Swap(u))
		report(mask.CompareAndSwap(0, 1))
		report(mask.CompareAndSwap(u, 42))
		fmt.Println(mask.Load())
		atomic.StoreUint32(&c, 4294967295)
		fmt.Println(atomic.AddUint32(&c, u))
		fmt.Println(atomic.AndUint32(&c, u))
		fmt.Println(atomic.OrUint32(&c, 7))
		fmt.Println(atomic.SwapUint32(&c, u))
		report(atomic.CompareAndSwapUint32(&c, 0, 1))
		report(atomic.CompareAndSwapUint32(&c, u, 42))
		fmt.Println(atomic.LoadUint32(&c))
		wide.Store(18446744073709551615)
		fmt.Println(wide.Add(v))
		fmt.Println(wide.And(v))
		fmt.Println(wide.Or(7))
		fmt.Println(wide.Swap(v))
		report(wide.CompareAndSwap(0, 1))
		report(wide.CompareAndSwap(v, 42))
		fmt.Println(wide.Load())
		atomic.StoreUint64(&d, 18446744073709551615)
		fmt.Println(atomic.AddUint64(&d, v))
		fmt.Println(atomic.AndUint64(&d, v))
		fmt.Println(atomic.OrUint64(&d, 7))
		fmt.Println(atomic.SwapUint64(&d, v))
		report(atomic.CompareAndSwapUint64(&d, 0, 1))
		report(atomic.CompareAndSwapUint64(&d, v, 42))
		fmt.Println(atomic.LoadUint64(&d))
		addr.Store(18446744073709551615)
		fmt.Println(addr.Add(w))
		fmt.Println(addr.And(w))
		fmt.Println(addr.Or(7))
		fmt.Println(addr.Swap(w))
		report(addr.CompareAndSwap(0, 1))
		report(addr.CompareAndSwap(w, 42))
		fmt.Println(addr.Load())
		atomic.StoreUintptr(&p, 18446744073709551615)
		fmt.Println(atomic.AddUintptr(&p, w))
		fmt.Println(atomic.AndUintptr(&p, w))
		fmt.Println(atomic.OrUintptr(&p, 7))
		fmt.Println(atomic.SwapUintptr(&p, w))
		report(atomic.CompareAndSwapUintptr(&p, 0, 1))
		report(atomic.CompareAndSwapUintptr(&p, w, 42))
		fmt.Println(atomic.LoadUintptr(&p))
	}
}
