//go:build ignore

// Copyright 2010, 2015 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/image/geom_test.go and image_test.go.
// See src/slices/LICENSE and PATENTS.
package main

import (
	"bytes"
	"encoding/binary"
	"fmt"
	"image"
	"image/color"
	"os"
)

var out bytes.Buffer

func point(p image.Point) {
	put(p.X)
	put(p.Y)
}
func put(v int) {
	if err := binary.Write(&out, binary.LittleEndian, int64(v)); err != nil {
		panic(err)
	}
}
func rect(v image.Rectangle) {
	point(v.Min)
	point(v.Max)
}
func flag(v bool) {
	if v {
		out.WriteByte(1)
	} else {
		out.WriteByte(0)
	}
}
func geometry() {
	rs := []image.Rectangle{
		image.Rect(0, 0, 10, 10), image.Rect(10, 0, 20, 10), image.Rect(1, 2, 3, 4),
		image.Rect(4, 6, 10, 10), image.Rect(2, 3, 12, 5), image.Rect(-1, -2, 0, 0),
		image.Rect(-1, -2, 4, 6), image.Rect(-10, -20, 30, 40), image.Rect(8, 8, 8, 8),
		image.Rect(88, 88, 88, 88), image.Rect(6, 5, 4, 3), {Min: image.Pt(3, 4), Max: image.Pt(1, 2)},
	}
	for _, r := range rs {
		rect(r.Canon())
		point(r.Size())
		for n := -4; n <= 12; n++ {
			rect(r.Inset(n))
		}
		for _, s := range rs {
			rect(r.Intersect(s))
			rect(r.Union(s))
			flag(r.Overlaps(s))
			flag(r.In(s))
			flag(r.Eq(s))
			rect(r.Add(s.Min))
			rect(r.Sub(s.Max))
		}
		for y := -20; y <= 20; y++ {
			for x := -20; x <= 20; x++ {
				p := image.Pt(x, y)
				flag(p.In(r))
				if !r.Empty() {
					point(p.Mod(r))
				}
			}
		}
	}
}

type buffer interface {
	image.RGBA64Image
	Set(int, int, color.Color)
	SetRGBA64(int, int, color.RGBA64)
	Opaque() bool
	PixOffset(int, int) int
}

func fill(p buffer, data []byte, stride int) {
	r := p.Bounds()
	rect(r)
	put(stride)
	flag(p.Opaque())
	for y := r.Min.Y - 1; y <= r.Max.Y; y++ {
		for x := r.Min.X - 1; x <= r.Max.X; x++ {
			i := (y-r.Min.Y+1)*43 + x - r.Min.X + 1
			c := color.NYCbCrA{YCbCr: color.YCbCr{Y: byte(i * 31), Cb: byte(i*27 + 1), Cr: byte(i * 13)}, A: byte(i)}
			if i%2 == 0 {
				p.Set(x, y, c)
			} else {
				p.SetRGBA64(x, y, color.RGBA64Model.Convert(c).(color.RGBA64))
			}
			q := p.RGBA64At(x, y)
			put(int(q.R))
			put(int(q.G))
			put(int(q.B))
			put(int(q.A))
			put(p.PixOffset(x, y))
		}
	}
	out.Write(data)
	flag(p.Opaque())
	for y := r.Min.Y; y < r.Max.Y; y++ {
		for x := r.Min.X; x < r.Max.X; x++ {
			p.Set(x, y, color.Opaque)
		}
	}
	out.Write(data)
	flag(p.Opaque())
}
func main() {
	geometry()
	for i := 0; i < 6; i++ {
		r := image.Rect(-9+i, 3-i, 6*i-9, 2*i+3)
		p0 := image.NewRGBA(r)
		fill(p0, p0.Pix, p0.Stride)
		p1 := image.NewRGBA64(r)
		fill(p1, p1.Pix, p1.Stride)
		p2 := image.NewNRGBA(r)
		fill(p2, p2.Pix, p2.Stride)
		p3 := image.NewNRGBA64(r)
		fill(p3, p3.Pix, p3.Stride)
		p4 := image.NewAlpha(r)
		fill(p4, p4.Pix, p4.Stride)
		p5 := image.NewAlpha16(r)
		fill(p5, p5.Pix, p5.Stride)
		p6 := image.NewGray(r)
		fill(p6, p6.Pix, p6.Stride)
		p7 := image.NewGray16(r)
		fill(p7, p7.Pix, p7.Stride)
		p8 := image.NewCMYK(r)
		fill(p8, p8.Pix, p8.Stride)
	}
	if err := os.WriteFile("target/stdlib-research/image/want.bin", out.Bytes(), 0600); err != nil {
		panic(err)
	}
	fmt.Println(out.Len())
}
