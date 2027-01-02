//go:build ignore

// Copyright 2014 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/sync/atomic/value.go and value_test.go.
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

func dump(v int, ok bool) {
	fmt.Println(v)
	report(ok)
}

func pair(input any) (int, bool) {
	if input == nil {
		return 0, false
	}
	return input.(int), true
}

func trial(i int) {
	var m atomic.Value
	first, exists := pair(m.Load())
	dump(first, exists)
	report(m.CompareAndSwap(0, 42))
	v := i*536870911 - 997
	if i%3 == 0 {
		m.Store(v)
	} else if i%3 == 1 {
		prev, had := pair(m.Swap(v))
		dump(prev, had)
	} else {
		report(m.CompareAndSwap(nil, v))
	}
	report(m.CompareAndSwap(nil, 7))
	stored, full := pair(m.Load())
	dump(stored, full)
	report(m.CompareAndSwap(v-1, 0))
	report(m.CompareAndSwap(v, 0))
	before, found := pair(m.Swap(-v))
	dump(before, found)
	after, present := pair(m.Load())
	dump(after, present)
	m.Store(0)
	report(m.CompareAndSwap(nil, -1))
	report(m.CompareAndSwap(0, -1))
}

func main() {
	for i := 0; i < 1536; i++ {
		trial(i)
	}
}
