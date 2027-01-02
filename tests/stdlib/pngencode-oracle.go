//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/image/png/writer_test.go.
// See src/slices/LICENSE and PATENTS.
package main

import (
	"bytes"
	"compress/zlib"
	"encoding/binary"
	"fmt"
	"image"
	"image/color"
	"image/png"
	"io"
	"os"
)

const base = "target/stdlib-research/pngencode/"

func picture(w, h, mode int) image.Image {
	p := image.NewNRGBA64(image.Rect(-7, 5, w-7, h+5))
	seed := 17
	for y := 0; y < h; y++ {
		for x := 0; x < w; x++ {
			seed = seed * 48271 % 2147483647
			a := uint16(seed >> 7)
			if (x+y)%5 == 0 {
				a = 0
			}
			if mode == 0 {
				a = 65535
			}
			c := color.NRGBA64{R: uint16(seed), G: uint16(seed >> 12), B: uint16(x*8191 + y*703), A: a}
			if mode == 2 {
				c = color.NRGBA64Model.Convert(color.RGBA64Model.Convert(c)).(color.NRGBA64)
			}
			p.SetNRGBA64(x-7, y+5, c)
		}
	}
	return p
}

func indexed(n int) image.Image {
	pal := make(color.Palette, n)
	for i := range pal {
		a := 255
		if i%3 == 0 {
			a = i
		}
		c := color.NRGBA{R: byte(i), G: byte(255 - i), B: byte(i * 91), A: byte(a)}
		pal[i] = color.RGBA64Model.Convert(c)
	}
	p := image.NewPaletted(image.Rect(-1, 2, 36, 15), pal)
	for y := 0; y < 13; y++ {
		for x := 0; x < 37; x++ {
			p.SetColorIndex(x-1, y+2, uint8((x*19+y*51)%n))
		}
	}
	return p
}

// Compare the metadata and decompressed scanlines independent of the
// selected DEFLATE representation and chunk boundaries.
func chunks(data []byte) ([]byte, int) {
	var out, body bytes.Buffer
	count := 0
	for i := 8; i < len(data); {
		n := int(binary.BigEndian.Uint32(data[i:]))
		if string(data[i+4:i+8]) == "IDAT" {
			body.Write(data[i+8 : i+8+n])
			count++
		} else {
			out.Write(data[i : i+12+n])
		}
		i += 12 + n
	}
	r, err := zlib.NewReader(&body)
	if err != nil {
		panic(err)
	}
	if _, err = io.Copy(&out, r); err != nil {
		panic(err)
	}
	if err = r.Close(); err != nil {
		panic(err)
	}
	return out.Bytes(), count
}

func main() {
	data, err := os.ReadFile(base + "cases.bin")
	if err != nil {
		panic(err)
	}
	input := bytes.NewReader(data)
	cases, multi, pixels := 0, 0, 0
	compare := func(e *png.Encoder, p image.Image) {
		var n uint32
		if err := binary.Read(input, binary.BigEndian, &n); err != nil || int(n) > input.Len() {
			panic("missing case")
		}
		raw := make([]byte, n)
		if _, err := io.ReadFull(input, raw); err != nil {
			panic(err)
		}
		var expected bytes.Buffer
		if err := e.Encode(&expected, p); err != nil {
			panic(err)
		}
		r := bytes.NewReader(raw)
		got, err := png.Decode(r)
		if err != nil || r.Len() != 0 {
			panic(fmt.Sprint(cases, err))
		}
		want, err := png.Decode(bytes.NewReader(expected.Bytes()))
		if err != nil {
			panic(err)
		}
		b := want.Bounds()
		if b != got.Bounds() {
			panic("bounds")
		}
		for y := 0; y < b.Dy(); y++ {
			for x := 0; x < b.Dx(); x++ {
				if color.RGBA64Model.Convert(got.At(x, y)) != color.RGBA64Model.Convert(want.At(x, y)) {
					panic(fmt.Sprint("pixel ", cases, x, y))
				}
				pixels++
			}
		}
		a, count := chunks(raw)
		bdata, _ := chunks(expected.Bytes())
		if !bytes.Equal(a, bdata) {
			panic(fmt.Sprint("filtered data ", cases, len(a), len(bdata)))
		}
		if count > 1 {
			multi++
		}
		cases++
	}
	for _, level := range []png.CompressionLevel{0, -1, -2, -3, 42} {
		e := png.Encoder{CompressionLevel: level}
		for mode := 0; mode < 3; mode++ {
			compare(&e, picture(1, 1, mode))
			compare(&e, picture(8, 13, mode))
			compare(&e, picture(113, 75, mode))
		}
		for _, n := range []int{1, 2, 3, 4, 5, 16, 17, 255, 256} {
			compare(&e, indexed(n))
		}
	}
	if input.Len() != 0 || cases != 90 || multi == 0 {
		panic("coverage")
	}
	fmt.Println(cases, "files", multi, "multi-IDAT", pixels, "pixels")
}
