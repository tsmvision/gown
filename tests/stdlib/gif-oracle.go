//go:build ignore

// Copyright 2013 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/image/gif/reader_test.go.
// See src/slices/LICENSE and PATENTS.
package main

import (
	"bytes"
	"compress/lzw"
	"encoding/binary"
	"fmt"
	"image"
	"image/color"
	"image/gif"
	"os"
	"path/filepath"
)

const base = "target/stdlib-research/gif/"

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
	cfg, err := gif.DecodeConfig(r)
	if err != nil {
		out.WriteByte(0)
	} else {
		out.WriteByte(1)
		record(out, r.Len())
		record(out, cfg.Width)
		record(out, cfg.Height)
		t, _ := cfg.ColorModel.(color.Palette)
		table(out, t)
	}
	r.Reset(raw)
	img, err := gif.Decode(r)
	if err != nil {
		out.WriteByte(0)
		return false
	}
	out.WriteByte(1)
	record(out, r.Len())
	p := img.(*image.Paletted)
	b := p.Bounds()
	for _, v := range []int{b.Min.X, b.Min.Y, b.Max.X, b.Max.Y, p.Stride} {
		record(out, v)
	}
	table(out, p.Palette)
	out.Write(p.Pix)
	return true
}

func encodeLZW(data []byte) []byte {
	var b bytes.Buffer
	z := lzw.NewWriter(&b, lzw.LSB, 2)
	if _, err := z.Write(data); err != nil {
		panic(err)
	}
	if err := z.Close(); err != nil {
		panic(err)
	}
	return b.Bytes()
}

func block(p []byte) []byte {
	if len(p) == 0 {
		return nil
	}
	return append([]byte{byte(len(p))}, p...)
}

func together(parts ...[]byte) []byte { return bytes.Join(parts, nil) }

func smallCases() [][]byte {
	h := []byte("GIF89a\x02\x00\x01\x00\x80\x00\x00")
	pal := []byte{16, 32, 48, 64, 80, 96}
	descriptor := []byte{44, 0, 0, 0, 0, 2, 0, 1, 0, 0}
	end := []byte{0, 59}
	prefix := together(h, pal, descriptor, []byte{2})
	payload := encodeLZW([]byte{0, 1})
	pixels := together([]byte{2}, block(payload), end)
	good := together(h, pal, descriptor, pixels)
	var cases [][]byte
	for i := 0; i <= len(good); i++ {
		cases = append(cases, good[:i])
	}
	for i := range good {
		b := bytes.Clone(good)
		b[i] ^= 1
		cases = append(cases, b)
	}
	for n := 0; n < 5; n++ {
		for extra := 0; extra < 4; extra++ {
			for next := 0; next < 4; next++ {
				var v []byte
				if n != 0 {
					v = encodeLZW(make([]byte, n))
				}
				v = append(v, bytes.Repeat([]byte{2}, extra)...)
				cases = append(cases, together(prefix, block(v), block(bytes.Repeat([]byte{2}, next)), end))
			}
		}
	}
	for i := 0; i <= len(payload); i++ {
		cases = append(cases, together(prefix, block(payload[:i]), block(payload[i:]), end))
	}
	for _, ext := range [][]byte{{33, 254, 1, 42, 0}, {33, 1, 12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0}, {33, 249, 4, 1, 0, 0, 1, 0}, {33, 249, 3, 1, 0, 0, 1, 0}, {33, 249, 4, 1, 0, 0, 1, 2}, {33, 2, 0}, []byte("\x21\xff\x0bNETSCAPE2.0\x03\x01\x04\x00\x00")} {
		cases = append(cases, together(h, pal, ext, descriptor, pixels))
	}
	for _, ti := range []byte{0, 1, 2, 5, 255} {
		ext := []byte{33, 249, 4, 1, 0, 0, ti, 0}
		data := together([]byte{2}, block(encodeLZW([]byte{0, 2})), end)
		cases = append(cases, together(h, pal, ext, descriptor, data))
	}
	local := bytes.Clone(descriptor)
	local[9] = 128
	noTable := bytes.Clone(h)
	noTable[10] = 0
	cases = append(cases, together(noTable, local, pal, pixels), together(noTable, descriptor, pixels), together(h, pal, local, pal, pixels))
	for _, version := range []string{"GIF87a", "GIF89a", "GIF88a"} {
		for _, v := range [][4]byte{{0, 0, 1, 1}, {1, 0, 1, 1}, {2, 0, 1, 1}, {0, 1, 1, 1}, {1, 1, 0, 0}, {3, 1, 0, 0}} {
			p := []byte{44, v[0], 0, v[1], 0, v[2], 0, v[3], 0, 0, 2}
			data := encodeLZW(make([]byte, int(v[2])*int(v[3])))
			cases = append(cases, together([]byte(version), h[6:], pal, p, block(data), end))
		}
	}
	return cases
}

func examples() [][]byte {
	var cases [][]byte
	paths, err := filepath.Glob(base + "src/image/testdata/*.gif")
	if err != nil || len(paths) != 5 {
		panic("extract GIF fixtures from go1.27.5")
	}
	for _, path := range paths {
		p, err := os.ReadFile(path)
		if err != nil {
			panic(err)
		}
		cases = append(cases, p)
	}
	return append(cases, smallCases()...)
}

func main() {
	var input, out bytes.Buffer
	cases := examples()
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
