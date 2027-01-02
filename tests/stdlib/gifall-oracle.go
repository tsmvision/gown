//go:build ignore

// Copyright 2013 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/image/gif/reader_test.go.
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
)

const base = "target/stdlib-research/gifall/"

func record(out *bytes.Buffer, v int) { binary.Write(out, binary.BigEndian, uint32(v)) }

func table(out *bytes.Buffer, p color.Palette) {
	record(out, len(p))
	for _, c := range p {
		r, g, b, a := c.RGBA()
		for _, v := range []uint32{r, g, b, a} {
			out.WriteByte(byte(v >> 8))
			out.WriteByte(byte(v))
		}
	}
}

func analyze(out *bytes.Buffer, raw []byte) bool {
	r := bytes.NewReader(raw)
	g, err := gif.DecodeAll(r)
	if err != nil {
		out.WriteByte(0)
		return false
	}
	out.WriteByte(1)
	record(out, r.Len())
	record(out, g.Config.Width)
	record(out, g.Config.Height)
	record(out, g.LoopCount+1)
	record(out, int(g.BackgroundIndex))
	t, _ := g.Config.ColorModel.(color.Palette)
	table(out, t)
	record(out, len(g.Image))
	for i, p := range g.Image {
		b := p.Bounds()
		for _, v := range []int{g.Delay[i], int(g.Disposal[i]), b.Min.X, b.Min.Y, b.Max.X, b.Max.Y, p.Stride} {
			record(out, v)
		}
		table(out, p.Palette)
		out.Write(p.Pix)
	}
	return true
}

func makeGIF(n, loop int, global bool) []byte {
	var out bytes.Buffer
	bg := color.RGBA{16, 32, 48, 255}
	pal := color.Palette{bg, color.White, color.Black, color.Transparent}
	g := gif.GIF{LoopCount: loop, BackgroundIndex: 2, Config: image.Config{Width: 13, Height: 12}}
	if global {
		g.Config.ColorModel = pal
	}
	for i := 0; i < n; i++ {
		t := pal
		if i%3 == 2 {
			t = color.Palette{color.Black, color.White}
		}
		p := image.NewPaletted(image.Rect(i%7, i%6, i%7+6, i%6+5), t)
		for j := range p.Pix {
			p.Pix[j] = byte((j + i) % len(t))
		}
		g.Image = append(g.Image, p)
		g.Disposal = append(g.Disposal, byte(i%4))
		g.Delay = append(g.Delay, (i*743)%65536)
	}
	if err := gif.EncodeAll(&out, &g); err != nil {
		panic(err)
	}
	return out.Bytes()
}

func main() {
	raw, err := os.ReadFile("target/stdlib-research/gif/cases.bin")
	if err != nil {
		panic(err)
	}
	var cases [][]byte
	for len(raw) > 0 {
		n := int(binary.BigEndian.Uint32(raw))
		cases = append(cases, raw[4:4+n])
		raw = raw[4+n:]
	}
	for _, count := range []int{1, 2, 5, 16, 101} {
		for _, loop := range []int{-1, 0, 1, 65535} {
			for _, global := range []bool{true, false} {
				v := makeGIF(count, loop, global)
				cases = append(cases, append(bytes.Clone(v), 1, 2, 3), v[:len(v)-1])
			}
		}
	}
	probe := makeGIF(3, 0, true)
	for i := 0; i < len(probe); i++ {
		cases = append(cases, probe[:i])
	}
	var input, out bytes.Buffer

	success := 0
	for _, raw := range cases {
		record(&input, len(raw))
		input.Write(raw)
		if analyze(&out, raw) {
			success++
		}
	}
	if os.WriteFile(base+"cases.bin", input.Bytes(), 0600) != nil || os.WriteFile(base+"want.bin", out.Bytes(), 0600) != nil {
		panic("write")
	}
	fmt.Println(len(cases), "files", success, "decoded", out.Len(), "bytes")
}
