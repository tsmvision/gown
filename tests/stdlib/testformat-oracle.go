//go:build ignore

package main

import "fmt"

func main() {
	for i := -512; i < 512; i++ {
		fmt.Println(fmt.Sprintf("sample=%+07d hex=%#x bits=%08b rate=100%%", i, i, i))
		a := []any{i, -i}
		fmt.Println(fmt.Sprintf("spread=% d %v", a...))
	}
}
