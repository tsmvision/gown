//go:build ignore

// Copyright 2012 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/image/jpeg/dct_test.go.
// See src/slices/LICENSE and PATENTS.
package main

import (
	"bytes"
	"encoding/binary"
	"math/rand"
	"os"
)

func main() {
	var cases []block
	for _, v := range []int32{0, 255} {
		var b block
		for j := range b {
			b[j] = v
		}
		cases = append(cases, b)
		for j := range b {
			b[j] = 255 - v
			cases = append(cases, b)
			b[j] = v
		}
	}
	r := rand.New(rand.NewSource(123))
	for i := 0; i < 1000; i++ {
		var b block
		n := r.Int() % 65
		for j := 0; j < n; j++ {
			b[r.Int()%64] = r.Int31() % 256
		}
		cases = append(cases, b)
	}
	var input, want bytes.Buffer
	for _, b := range cases {
		for _, v := range b {
			input.WriteByte(byte(v))
		}
		a := b
		fdct(&a)
		idct(&b)
		binary.Write(&want, binary.BigEndian, a)
		binary.Write(&want, binary.BigEndian, b)
	}
	const base = "target/stdlib-research/jpegdecode/"
	if os.WriteFile(base+"samples.bin", input.Bytes(), 0600) != nil || os.WriteFile(base+"transforms.bin", want.Bytes(), 0600) != nil {
		panic("write")
	}
}
