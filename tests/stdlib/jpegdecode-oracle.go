//go:build ignore

// Copyright 2012 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/image/jpeg/reader_test.go.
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
	"path/filepath"
)

const base = "target/stdlib-research/jpegdecode/"

func corpus() [][]byte {
	paths, err := filepath.Glob(base + "src/image/testdata/*.jpeg")
	if err != nil || len(paths) != 30 {
		panic("extract go1.27.5 JPEG fixtures")
	}
	var cases [][]byte
	for _, path := range paths {
		p, err := os.ReadFile(path)
		if err != nil {
			panic(err)
		}
		cases = append(cases, p)
	}
	return cases
}

func segment(tag byte, p ...byte) []byte {
	b := binary.BigEndian.AppendUint16([]byte{255, tag}, uint16(len(p)+2))
	return append(b, p...)
}

func together(parts ...[]byte) []byte { return bytes.Join(parts, nil) }

func examples() [][]byte {
	cases := corpus()
	for _, sz := range []image.Point{{1, 1}, {3, 12}, {8, 8}, {9, 7}, {16, 17}, {33, 33}, {65, 17}} {
		rect := image.Rectangle{Max: sz}
		m := image.NewRGBA(rect)
		gray := image.NewGray(rect)
		for y := 0; y < sz.Y; y++ {
			for x := 0; x < sz.X; x++ {
				m.SetRGBA(x, y, color.RGBA{uint8(x*17 + 33), uint8(y*37 + 233), uint8(x*77 - y*27), 255})
				gray.SetGray(x, y, color.Gray{uint8(129 + x*17 - y*31)})
			}
		}
		for _, q := range []int{1, 2, 25, 50, 75, 90, 99, 100} {
			for _, im := range []image.Image{gray, m} {
				var buf bytes.Buffer
				if err := jpeg.Encode(&buf, im, &jpeg.Options{Quality: q}); err != nil {
					panic(err)
				}
				cases = append(cases, buf.Bytes())
			}
		}
	}
	// Single-symbol DC and AC tables exercise the marker boundaries.
	soi := []byte{255, 216}
	eoi := []byte{255, 217}
	sof := segment(192, 8, 0, 1, 0, 1, 1, 1, 17, 0)
	sos := segment(218, 1, 1, 0, 0, 63, 0)
	dht := segment(196, together([]byte{0, 1}, make([]byte, 15), []byte{1, 16, 1}, make([]byte, 16))...)
	q := segment(219, append([]byte{0}, bytes.Repeat([]byte{8}, 64)...)...)
	full := together(soi, sof, q, dht, sos, []byte{95}, eoi)
	for i := 0; i <= len(full); i++ {
		cases = append(cases, full[:i])
	}
	for _, value := range []byte{0, 1, 2, 3, 4, 7, 8, 15, 16, 17, 31, 32, 63, 64, 128, 255} {
		for _, p := range []int{6, 11, 12, 13, 14, 19, 88, 89, 104, 105, 106, 107, 123, 128, 129, 130, 131, 132, 133, 134} {
			v := bytes.Clone(full)
			v[p] = value
			cases = append(cases, v)
		}
	}
	for _, tag := range []byte{192, 193, 194} {
		for _, table := range [][]byte{q, segment(219, append([]byte{16}, bytes.Repeat([]byte{0, 8}, 64)...)...)} {
			frame := bytes.Clone(sof)
			frame[1] = tag
			cases = append(cases, together(soi, frame, table, dht, sos, []byte{95}, eoi))
			cases = append(cases, together(soi, frame, table, dht, segment(218, 1, 1, 0, 0, 0, 1), []byte{127}, segment(218, 1, 1, 0, 0, 0, 16), []byte{255, 0}, eoi))
		}
	}
	for _, raw := range [][]byte{nil, {255}, {255, 1}, {255, 255}, {0}, {95}, {255, 208}, {255, 209}, {255, 255, 208}, {255, 0, 255, 208}, {255, 0}} {
		cases = append(cases, together(soi, segment(192, 8, 0, 1, 0, 9, 1, 1, 17, 0), segment(221, 0, 1), q, dht, sos, []byte{95}, raw, []byte{31}, eoi))
	}
	// CMYK and YCCK with four independently coded constant planes.
	for _, tag := range []int{0, 1, 2, -1} {
		var adobe []byte
		if tag >= 0 {
			adobe = segment(238, 65, 100, 111, 98, 101, 0, 100, 0, 0, 0, 0, byte(tag))
		}
		cases = append(cases, together(soi, adobe, segment(192, 8, 0, 5, 0, 7, 4, 1, 17, 0, 2, 17, 0, 3, 17, 0, 4, 17, 0), q, dht, segment(218, 4, 1, 0, 2, 0, 3, 0, 4, 0, 0, 63, 0), []byte{0x41, 0x2f}, eoi))
	}
	return cases
}

func record(out *bytes.Buffer, v uint32) { binary.Write(out, binary.BigEndian, v) }

func analyze(out *bytes.Buffer, raw []byte) bool {
	r := bytes.NewReader(raw)
	p, err := jpeg.Decode(r)
	if err != nil {
		out.WriteByte(0)
		return false
	}
	out.WriteByte(1)
	b := p.Bounds()
	record(out, uint32(b.Dx()))
	record(out, uint32(b.Dy()))
	for y := 0; y < b.Dy(); y++ {
		for x := 0; x < b.Dx(); x++ {
			r, g, b, a := p.At(x, y).RGBA()
			for _, v := range []uint32{r, g, b, a} {
				out.WriteByte(byte(v >> 8))
				out.WriteByte(byte(v))
			}
		}
	}
	return true
}

func main() {
	var input, out bytes.Buffer
	cases := examples()
	ok := 0
	for _, v := range cases {
		record(&input, uint32(len(v)))
		input.Write(v)
		if analyze(&out, v) {
			ok++
		}
	}
	if os.WriteFile(base+"cases.bin", input.Bytes(), 0600) != nil || os.WriteFile(base+"want.bin", out.Bytes(), 0600) != nil {
		panic("write")
	}
	fmt.Println(len(cases), "files", ok, "decoded", out.Len(), "bytes")
}
