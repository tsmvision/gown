//go:build ignore

// Copyright 2013 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/image/gif/writer_test.go.
// See src/slices/LICENSE and PATENTS.
package main

import (
	"bytes"
	"encoding/binary"
	"fmt"
	"image"
	"image/color"
	"image/gif"
	"os"
	"reflect"
)

func read(path string) *bytes.Reader {
	p, err := os.ReadFile(path)
	if err != nil {
		panic(err)
	}
	return bytes.NewReader(p)
}

func next(r *bytes.Reader) []byte {
	var n uint32
	if err := binary.Read(r, binary.BigEndian, &n); err != nil || int(n) > r.Len() {
		panic("short corpus")
	}
	buf := make([]byte, n)
	if _, err := r.Read(buf); err != nil {
		panic(err)
	}
	return buf
}

func picture() *image.NRGBA64 {
	p := image.NewNRGBA64(image.Rect(-3, 4, 30, 23))
	for y := 0; y < 19; y++ {
		for x := 0; x < 33; x++ {
			c := color.NRGBA64{R: uint16(x * 1798), G: uint16(y * 3117), B: uint16(x * y * 733), A: uint16((x + y) * 1591)}
			p.SetNRGBA64(x-3, y+4, c)
		}
	}
	return p
}

func main() {
	input := read("target/stdlib-research/gifall/cases.bin")
	actual := read("target/stdlib-research/gifencode/cases.bin")
	cases, frames, pixels, same := 0, 0, 0, 0
	check := func(raw []byte, err error) {
		if err != nil {
			panic(err)
		}
		b := next(actual)
		want, err := gif.DecodeAll(bytes.NewReader(raw))
		if err != nil {
			panic(err)
		}
		source := bytes.NewReader(b)
		got, err := gif.DecodeAll(source)
		if err != nil || source.Len() != 0 || !reflect.DeepEqual(got, want) {
			panic(fmt.Sprint("case ", cases, " ", err))
		}
		if bytes.Equal(raw, b) {
			same++
		}
		cases++
		frames += len(got.Image)
		for _, p := range got.Image {
			pixels += len(p.Pix)
		}
	}
	for input.Len() > 0 {
		g, err := gif.DecodeAll(bytes.NewReader(next(input)))
		if err != nil || g.Image[0].Bounds().Empty() {
			continue
		}
		var seq, still bytes.Buffer
		err = gif.EncodeAll(&seq, g)
		check(seq.Bytes(), err)
		err = gif.Encode(&still, g.Image[0], nil)
		check(still.Bytes(), err)
	}
	for _, limit := range []int{-1, 0, 1, 2, 3, 4, 5, 8, 15, 16, 17, 31, 32, 33, 63, 64, 65, 127, 128, 129, 255, 256, 257} {
		var out bytes.Buffer
		err := gif.Encode(&out, picture(), &gif.Options{NumColors: limit})
		check(out.Bytes(), err)
	}
	if actual.Len() != 0 {
		panic("extra cases")
	}
	fmt.Println(cases, "files", frames, "frames", pixels, "pixels", same, "byte-identical")
}
