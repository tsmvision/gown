//go:build ignore

// Copyright 2014 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/context/context.go and x_test.go.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
package main

import (
	"context"
	"fmt"
)

func printValue(ctx context.Context, key int) {
	v, ok := ctx.Value(key).(int)
	if ok {
		fmt.Println(v)
	} else {
		fmt.Println("none")
	}
}

func main() {
	for n := 0; n < 256; n++ {
		root := context.WithValue(context.TODO(), -1, n)
		parent, cancel := context.WithCancel(root)
		x := context.WithValue(parent, 1, n-127)
		y := context.WithValue(x, 1, n%7)
		z := context.WithoutCancel(y)
		child, stop := context.WithCancel(z)
		cancel()
		<-y.Done()
		if y.Done() != parent.Done() || y.Err() != context.Canceled {
			fmt.Println("parent")
		}
		if z.Done() != nil || z.Err() != nil || child.Err() != nil {
			fmt.Println("detached")
		}
		printValue(root, 1)
		printValue(x, 1)
		printValue(y, 1)
		printValue(z, -1)
		printValue(child, 1)
		stop()
		if child.Err() != context.Canceled {
			fmt.Println("child")
		}
		printValue(child, -1)
		expired, finish := context.WithTimeout(y, 0)
		if expired.Err() != context.Canceled {
			fmt.Println("precedence")
		}
		finish()
	}
	var deep context.Context = context.TODO()
	for i := 0; i < 8192; i++ {
		deep = context.WithValue(deep, i, i+1)
	}
	printValue(deep, 0)
	printValue(deep, 8191)
	printValue(deep, 8192)
	if deep.Done() != nil || deep.Err() != nil {
		fmt.Println("deep")
	}
	fmt.Println("ok")
}
