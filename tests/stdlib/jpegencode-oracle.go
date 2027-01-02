//go:build ignore

// Copyright 2011 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/image/jpeg/writer_test.go.
// See src/slices/LICENSE and PATENTS.
package main

import (
	"bytes"
	"encoding/binary"
	"fmt"
	"image"
	"image/color"
	"image/jpeg"
	"os"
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

func main() {
	actual := read("target/stdlib-research/jpegencode/cases.bin")
	cases, total := 0, 0
	for _, quality := range []int{-7, 0, 1, 2, 24, 49, 50, 51, 75, 90, 99, 100, 101} {
		for _, size := range []image.Point{{1, 1}, {7, 9}, {8, 8}, {9, 15}, {16, 16}, {17, 17}, {33, 19}, {129, 91}} {
			rect := image.Rect(-3, 4, size.X-3, size.Y+4)
			gray := image.NewGray(rect)
			p := image.NewRGBA(rect)
			n := image.NewNRGBA64(rect)
			for y := 0; y < size.Y; y++ {
				for x := 0; x < size.X; x++ {
					v := uint8(x*17 + y*71)
					gray.SetGray(x-3, y+4, color.Gray{Y: v})
					p.SetRGBA(x-3, y+4, color.RGBA{R: v, G: uint8(y * 117), B: uint8(x*35 - y*11), A: 255})
					n.SetNRGBA64(x-3, y+4, color.NRGBA64{R: uint16(x * 1798), G: uint16(y * 3117), B: uint16(x * y * 733), A: uint16((x + y) * 1591)})
				}
			}
			check := func(m image.Image) {
				var out bytes.Buffer
				if err := jpeg.Encode(&out, m, &jpeg.Options{Quality: quality}); err != nil {
					panic(err)
				}
				raw := next(actual)
				if !bytes.Equal(raw, out.Bytes()) {
					panic(fmt.Sprintf("case %d, %T %v Q=%d, got %d bytes, want %d", cases, m, size, quality, len(raw), out.Len()))
				}
				img, err := jpeg.Decode(bytes.NewReader(raw))
				if err != nil || img.Bounds().Size() != size {
					panic(fmt.Sprintf("case %d: %v", cases, err))
				}
				cases++
				total += len(raw)
			}
			check(gray)
			check(p)
			check(n)
			for ratio := image.YCbCrSubsampleRatio444; ratio <= image.YCbCrSubsampleRatio410; ratio++ {
				m := image.NewYCbCr(image.Rect(3, 4, size.X+3, size.Y+4), ratio)
				for i := range m.Y {
					m.Y[i] = uint8(i * 29)
				}
				for i := range m.Cb {
					m.Cb[i] = uint8(i*31 + 3)
				}
				for i := range m.Cr {
					m.Cr[i] = uint8(i*313 + 7)
				}
				check(m)
			}
		}
	}
	if actual.Len() != 0 {
		panic("extra files")
	}
	fmt.Println(cases, "files", total, "identical bytes")
}
