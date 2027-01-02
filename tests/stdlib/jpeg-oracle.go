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
	"image/color"
	"image/jpeg"
	"os"
	"path/filepath"
)

const base = "target/stdlib-research/jpeg/"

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
	soi := []byte{255, 216}
	sos := segment(218)
	app0 := segment(224, 74, 70, 73, 70, 0)
	adobe := segment(238, 65, 100, 111, 98, 101, 0, 100, 0, 0, 0, 0, 0)
	var basic []byte
	for _, info := range [][]byte{{1, 17, 0}, {1, 34, 0, 2, 17, 1, 3, 17, 1}, {82, 17, 0, 71, 17, 1, 66, 17, 1}, {1, 34, 0, 2, 17, 1, 3, 17, 1, 4, 34, 0}} {
		data := together([]byte{8, 0, 17, 0, 33, byte(len(info) / 3)}, info)
		for _, marker := range []byte{192, 193, 194, 195} {
			sof := segment(marker, data...)
			for _, pre := range [][]byte{nil, app0, adobe, together(adobe, app0), segment(254, make([]byte, 9001)...), {12, 34, 255, 0, 255, 209, 255, 255}} {
				cases = append(cases, together(soi, pre, sof, sos))
			}
		}
		if len(info) == 9 && info[0] == 1 {
			basic = segment(192, data...)
		}
	}
	v := together(soi, basic, sos)
	for i := 0; i < len(v); i++ {
		cases = append(cases, v[:i])
	}
	for i := 2; i < len(basic); i++ {
		for _, value := range []byte{0, 1, 2, 3, 4, 8, 17, 18, 33, 34, 49, 65, 68, 255} {
			b := bytes.Clone(basic)
			b[i] = value
			cases = append(cases, together(soi, b, sos))
		}
	}
	for i := 0; i < 256; i++ {
		b := bytes.Clone(basic)
		b[11] = byte(i)
		cases = append(cases, together(soi, b, sos))
	}
	for _, middle := range [][]byte{basic, adobe, segment(196), segment(219), segment(221), segment(239), segment(191), segment(223), {255, 217}, {255, 218, 0, 1}, {255, 255, 255}} {
		cases = append(cases, together(soi, basic, middle, sos))
	}
	cases = append(cases, together(soi, app0, basic), together(soi, basic), together(soi, sos))
	cases = append(cases, together(soi, []byte{255, 255, 0}, basic, sos), together(soi, []byte{255, 0}, basic, sos))
	return cases
}

func record(out *bytes.Buffer, v int) { binary.Write(out, binary.BigEndian, uint32(v)) }
func analyze(out *bytes.Buffer, raw []byte) bool {
	r := bytes.NewReader(raw)
	cfg, err := jpeg.DecodeConfig(r)
	if err != nil {
		out.WriteByte(0)
		return false
	}
	out.WriteByte(1)
	record(out, cfg.Width)
	record(out, cfg.Height)
	name := map[color.Model]string{color.GrayModel: "Gray", color.RGBAModel: "RGBA", color.YCbCrModel: "YCbCr", color.CMYKModel: "CMYK"}[cfg.ColorModel]
	if name == "" {
		panic("model")
	}
	out.WriteString(name)
	return true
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
