//go:build ignore

// Copyright 2011 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/image/color/ycbcr_test.go and color_test.go.
// See src/slices/LICENSE and PATENTS.
package main

import (
	"bytes"
	"encoding/binary"
	"fmt"
	"image/color"
	"image/color/palette"
	"os"
)

var out bytes.Buffer

func transforms() {
	for i := 0; i < 256; i += 7 {
		for j := 0; j < 256; j += 5 {
			for l := 0; l < 256; l += 3 {
				x, y, z := byte(i), byte(j), byte(l)
				a, b, c := color.RGBToYCbCr(x, y, z)
				r, g, blue := color.YCbCrToRGB(x, y, z)
				cyan, m, yellow, black := color.RGBToCMYK(x, y, z)
				u, v, w := color.CMYKToRGB(cyan, m, yellow, black)
				out.Write([]byte{a, b, c, r, g, blue, cyan, m, yellow, black, u, v, w})
				for k := 0; k < 256; k += 11 {
					rr, gg, bb := color.CMYKToRGB(x, y, z, byte(k))
					out.Write([]byte{rr, gg, bb})
				}
			}
		}
	}
}
func channels(c color.Color) {
	r, g, b, a := c.RGBA()
	var pixel [8]byte
	for i, v := range []uint32{r, g, b, a} {
		binary.LittleEndian.PutUint16(pixel[i*2:], uint16(v))
	}
	out.Write(pixel[:])
}

// Exercise the RGBA protocol that is visible through a Gown shared
// interface, including conversion of a custom implementation.
type sample struct{ color.Color }

func models(c color.Color) {
	for _, m := range []color.Model{
		color.RGBAModel, color.RGBA64Model, color.NRGBAModel, color.NRGBA64Model,
		color.AlphaModel, color.Alpha16Model, color.GrayModel, color.Gray16Model,
		color.YCbCrModel, color.NYCbCrAModel, color.CMYKModel,
	} {
		channels(m.Convert(sample{c}))
	}
}
func main() {
	transforms()
	plan, web := color.Palette(palette.Plan9), color.Palette(palette.WebSafe)
	for _, p := range []color.Palette{plan, web} {
		for _, c := range p {
			channels(c)
		}
	}
	for i := 0; i < 4096; i++ {
		r, g, b, a := byte(i*47+21), byte(i*29+1), byte(i*13+76), byte(i)
		r16, g16, b16, a16 := uint16(i*3113+1597), uint16(i*31847+211), uint16(i*479+603), uint16(i*1231)
		y := color.NRGBA{R: r, G: g, B: b, A: a}
		n := color.NRGBA64{R: r16, G: g16, B: b16, A: a16}
		v := color.YCbCr{Y: r, Cb: g, Cr: b}
		channels(color.RGBA{R: r, G: g, B: b, A: a})
		channels(y)
		channels(color.RGBA64{R: r16, G: g16, B: b16, A: a16})
		channels(n)
		channels(v)
		channels(color.NYCbCrA{YCbCr: v, A: a})
		channels(color.CMYK{C: r, M: g, Y: b, K: a})
		models(y)
		models(n)
		for _, p := range []color.Palette{plan, web} {
			out.WriteByte(byte(p.Index(n)))
			channels(p.Convert(n))
		}
	}
	if err := os.WriteFile("target/stdlib-research/color/want.bin", out.Bytes(), 0600); err != nil {
		panic(err)
	}
	fmt.Println(out.Len())
}
