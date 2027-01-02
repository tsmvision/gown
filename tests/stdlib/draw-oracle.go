//go:build ignore

// Copyright 2009, 2011 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/image/draw/draw_test.go and clip_test.go.
// See src/slices/LICENSE and PATENTS.
package main

import (
	"bytes"
	"fmt"
	"image"
	"image/color"
	"image/color/palette"
	"image/draw"
	"os"
)

var out bytes.Buffer

func picture(r image.Rectangle, seed int64) *image.RGBA64 {
	dst := image.NewRGBA64(r)
	for y := r.Min.Y; y < r.Max.Y; y++ {
		for x := r.Min.X; x < r.Max.X; x++ {
			seed = seed * 48271 % 2147483647
			dst.Set(x, y, color.NRGBA64{R: uint16(seed), G: uint16(seed >> 6), B: uint16(seed >> 12), A: uint16(seed >> 15)})
		}
	}
	return dst
}
func compare(op draw.Op) {
	b := image.Rect(-3, 2, 18, 19)
	src := picture(image.Rect(4, -3, 22, 11), 733)
	mask := picture(image.Rect(-5, -8, 8, 13), 91)
	for i := 0; i < 128; i++ {
		r := image.Rect(i%13-10, i%11-4, 7+i%18, 5+i%16)
		sp := image.Pt(i%16, i%19-9)
		mp := image.Pt(i%17-12, i%21-15)
		dst := picture(b, int64(i+1))
		draw.Draw(dst, r, src, sp, op)
		out.Write(dst.Pix)
		draw.DrawMask(dst, r, src, sp, mask, mp, op)
		out.Write(dst.Pix)
	}
	for dy := -5; dy <= 5; dy++ {
		for dx := -5; dx <= 5; dx++ {
			p := picture(b, 81)
			draw.Draw(p, b, p, image.Pt(dx-3, dy+2), op)
			out.Write(p.Pix)
		}
	}
}
func main() {
	compare(draw.Src)
	compare(draw.Over)
	r := image.Rect(-8, -5, 112, 78)
	src := picture(r, 67)
	for _, table := range []color.Palette{palette.Plan9, palette.WebSafe} {
		p := image.NewPaletted(r, table)
		draw.FloydSteinberg.Draw(p, r, src, r.Min)
		out.Write(p.Pix)
	}
	board := image.Rect(0, 0, 640, 480)
	dst := image.NewPaletted(board, color.Palette{color.Black, color.White})
	draw.FloydSteinberg.Draw(dst, board, image.NewUniform(color.Gray16{Y: 32767}), board.Min)
	out.Write(dst.Pix)
	if err := os.WriteFile("target/stdlib-research/draw/want.bin", out.Bytes(), 0600); err != nil {
		panic(err)
	}
	fmt.Println(out.Len())
}
