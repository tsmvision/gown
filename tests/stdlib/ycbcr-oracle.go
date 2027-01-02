//go:build ignore

// Copyright 2012 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/image/ycbcr_test.go.
// See src/slices/LICENSE and PATENTS.
package main

import (
	"bytes"
	"image"
	"image/color"
	"os"
)

func word(out *bytes.Buffer, n int) {
	out.WriteByte(byte((n >> 8) & 255))
	out.WriteByte(byte(n & 255))
}

func pixel(out *bytes.Buffer, c color.RGBA64) {
	word(out, int(c.R))
	word(out, int(c.G))
	word(out, int(c.B))
	word(out, int(c.A))
}

func paint(p *image.YCbCr) {
	r := p.Bounds()
	lo := r.Min
	hi := r.Max
	for y := lo.Y; y < hi.Y; y++ {
		for x := lo.X; x < hi.X; x++ {
			yi := p.YOffset(x, y)
			ci := p.COffset(x, y)
			s := p.Y
			cb := p.Cb
			cr := p.Cr
			s[yi] = byte((16*y + x))
			cb[ci] = byte((y + 16*x))
			cr[ci] = byte((5*y + 7*x))
		}
	}
}

func compare(out *bytes.Buffer, r image.Rectangle, ratio image.YCbCrSubsampleRatio) {
	p := image.NewYCbCr(r, ratio)
	q := image.NewNYCbCrA(r, ratio)
	paint(p)
	paint(&q.YCbCr)
	alpha := q.A
	for i := 0; i < len(alpha); i++ {
		alpha[i] = byte((i*19 + 17))
	}
	label := ratio
	out.WriteString(label.String())
	word(out, p.YStride)
	word(out, p.CStride)
	word(out, q.AStride)
	word(out, len(p.Y))
	word(out, len(p.Cb))
	word(out, len(p.Cr))
	word(out, len(q.A))
	out.Write(p.Y)
	out.Write(p.Cb)
	out.Write(p.Cr)
	out.Write(q.A)
	if p.Opaque() {
		out.WriteByte(1)
	}
	if q.Opaque() {
		out.WriteByte(2)
	}
	lo := r.Min
	hi := r.Max
	for y := lo.Y - 1; y <= hi.Y; y++ {
		for x := lo.X - 1; x <= hi.X; x++ {
			word(out, p.YOffset(x, y))
			word(out, p.COffset(x, y))
			word(out, q.AOffset(x, y))
			c := p.YCbCrAt(x, y)
			a := q.NYCbCrAAt(x, y)
			out.WriteByte(byte(c.Y))
			out.WriteByte(byte(c.Cb))
			out.WriteByte(byte(c.Cr))
			out.WriteByte(byte(a.A))
			pixel(out, p.RGBA64At(x, y))
			pixel(out, q.RGBA64At(x, y))
		}
	}
}

func sweep(out *bytes.Buffer, bounds image.Rectangle) {
	for ratio := image.YCbCrSubsampleRatio(0); ratio < 7; ratio++ {
		compare(out, bounds.Add(image.Pt(0, 0)), ratio)
		compare(out, bounds.Add(image.Pt(1000, 1001)), ratio)
		compare(out, bounds.Add(image.Pt(5001, -400)), ratio)
		compare(out, bounds.Add(image.Pt(-701, -801)), ratio)
	}
}

func main() {
	var out bytes.Buffer
	sweep(&out, image.Rect(0, 0, 16, 16))
	sweep(&out, image.Rect(1, 0, 16, 16))
	sweep(&out, image.Rect(0, 1, 16, 16))
	sweep(&out, image.Rect(1, 1, 16, 16))
	sweep(&out, image.Rect(1, 1, 15, 16))
	sweep(&out, image.Rect(1, 1, 16, 15))
	sweep(&out, image.Rect(1, 1, 15, 15))
	sweep(&out, image.Rect(2, 3, 14, 15))
	sweep(&out, image.Rect(7, 0, 7, 16))
	sweep(&out, image.Rect(0, 8, 16, 8))
	sweep(&out, image.Rect(0, 0, 10, 11))
	sweep(&out, image.Rect(5, 6, 16, 16))
	sweep(&out, image.Rect(7, 7, 8, 8))
	sweep(&out, image.Rect(7, 8, 8, 9))
	sweep(&out, image.Rect(8, 7, 9, 8))
	sweep(&out, image.Rect(8, 8, 9, 9))
	sweep(&out, image.Rect(7, 7, 17, 17))
	sweep(&out, image.Rect(8, 8, 17, 17))
	sweep(&out, image.Rect(9, 9, 17, 17))
	sweep(&out, image.Rect(10, 10, 17, 17))
	if os.WriteFile("target/stdlib-research/ycbcr/want.bin", out.Bytes(), 384) != nil {
		panic("write")
	}
}
