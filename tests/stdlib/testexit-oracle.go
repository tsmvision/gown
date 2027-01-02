//go:build ignore

package main

import (
	"fmt"
	"testing"
)

func stop(t testing.TB, depth int) {
	defer fmt.Println(depth)
	if depth == 0 {
		t.SkipNow()
	}
	stop(t, depth-1)
	fmt.Println("resumed")
}

func main() {
	done := make(chan struct{})
	go func() {
		defer close(done)
		t := new(testing.T)
		stop(t, 1023)
		fmt.Println("resumed main")
	}()
	<-done
}
