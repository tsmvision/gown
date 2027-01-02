//go:build ignore

package main

import (
	"context"
	"fmt"
	"testing"
)

func observe(t testing.TB, n int) {
	first := t.Context()
	next := t.Context()
	if first.Done() == next.Done() && first.Err() == nil {
		fmt.Println(n)
	}
	t.Cleanup(func() {
		if first.Err() == context.Canceled && context.Cause(next) == context.Canceled {
			fmt.Println(-n)
		}
	})
}

func main() {
	matched := func(string, string) (bool, error) { return true, nil }
	run := func(t *testing.T) {
		for i := 1; i <= 1024; i++ {
			observe(t, i)
		}
	}
	testing.Main(matched, []testing.InternalTest{{Name: "TestContext", F: run}}, nil, nil)
}
