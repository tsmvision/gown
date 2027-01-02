//go:build ignore

package main

import (
	"fmt"
	"testing"
)

func register(t testing.TB, n int) {
	t.Cleanup(func() { fmt.Println(n) })
}

func main() {
	matched := func(string, string) (bool, error) { return true, nil }
	run := func(t *testing.T) {
		for i := 0; i < 2048; i++ {
			register(t, i)
		}
	}
	testing.Main(matched, []testing.InternalTest{{Name: "TestCleanup", F: run}}, nil, nil)
}
