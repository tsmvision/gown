//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/sync/mutex_test.go and rwmutex_test.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package main

import (
	"fmt"
	"sync"
)

func roundtrip(lock sync.Locker) {
	lock.Lock()
	lock.Unlock()
}

func result(ok bool) {
	if ok {
		fmt.Println(1)
	} else {
		fmt.Println(0)
	}
}

func release(m *sync.Mutex) {
	m.Lock()
	defer m.Unlock()
	result(m.TryLock())
}

func main() {
	var m sync.Mutex
	var rw sync.RWMutex
	reader := rw.RLocker()
	for i := 0; i < 256; i++ {
		release(&m)
		result(m.TryLock())
		result(m.TryLock())
		m.Unlock()
		roundtrip(&m)
		roundtrip(&rw)
		reader.Lock()
		result(rw.TryLock())
		result(rw.TryRLock())
		rw.RUnlock()
		reader.Unlock()
		result(rw.TryLock())
		result(rw.TryLock())
		result(rw.TryRLock())
		rw.Unlock()
		rw.RLock()
		result(rw.TryRLock())
		reader.Unlock()
		rw.RUnlock()
	}
	var tasks sync.WaitGroup
	output := make(chan int, 10)
	for task := 0; task < 10; task++ {
		tasks.Go(func() {
			for j := 0; j < 32; j++ {
				m.Lock()
				if m.TryLock() {
					fmt.Println(8)
				}
				m.Unlock()
				rw.Lock()
				if rw.TryLock() || rw.TryRLock() {
					fmt.Println(9)
				}
				rw.Unlock()
			}
			output <- 1
		})
	}
	tasks.Wait()
	for k := 0; k < 10; k++ {
		fmt.Println(<-output)
	}
}
