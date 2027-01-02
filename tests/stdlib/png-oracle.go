//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/image/png/reader_test.go.
// See src/slices/LICENSE and PATENTS.
package main

import (
	"bytes"
	"encoding/binary"
	"fmt"
	"hash/crc32"
	"image/color"
	"image/png"
	"io/fs"
	"os"
	"path/filepath"
)

const base = "target/stdlib-research/png/"

func corpus() [][]byte {
	var cases [][]byte
	err := filepath.WalkDir(base+"src/image/png/testdata", func(path string, entry fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if filepath.Ext(path) == ".png" {
			b, err := os.ReadFile(path)
			if err != nil {
				return err
			}
			cases = append(cases, b)
		}
		return nil
	})
	if err != nil || len(cases) != 48 {
		panic("extract the go1.27.5 PNG test data")
	}
	return cases
}

func chunk(kind string, b []byte) []byte {
	p := binary.BigEndian.AppendUint32(nil, uint32(len(b)))
	p = append(p, kind...)
	p = append(p, b...)
	return binary.BigEndian.AppendUint32(p, crc32.ChecksumIEEE(p[4:]))
}

func header(w, h uint32, depth, kind, pass byte) []byte {
	p := binary.BigEndian.AppendUint32(nil, w)
	p = binary.BigEndian.AppendUint32(p, h)
	p = append(p, depth, kind, 0, 0, pass)
	return append([]byte("\x89PNG\r\n\x1a\n"), chunk("IHDR", p)...)
}

func examples() [][]byte {
	cases := corpus()
	for _, depth := range []byte{0, 1, 2, 3, 4, 8, 16, 32} {
		for kind := byte(0); kind < 8; kind++ {
			for pass := byte(0); pass < 3; pass++ {
				b := header(12, 34, depth, kind, pass)
				b = append(b, chunk("PLTE", []byte{1, 2, 3, 4, 5, 6})...)
				b = append(b, chunk("tRNS", []byte{128, 180})...)
				cases = append(cases, b)
			}
		}
	}
	for _, size := range [][2]uint32{{0, 1}, {42, 0}, {1 << 31, 2}, {2147483646, 2147483646}, {1 << 30, 1 << 29}, {1, 2147483647}} {
		cases = append(cases, header(size[0], size[1], 8, 6, 0))
	}
	p := header(2, 2, 2, 3, 0)
	pl := chunk("PLTE", []byte{128, 64, 32, 255, 255, 255})
	t := chunk("tRNS", []byte{1, 200, 64})
	id := chunk("IDAT", nil)
	b := bytes.Join([][]byte{p, pl, t, id}, nil)
	for i := 0; i < len(b); i++ {
		cases = append(cases, b[:i])
		a := bytes.Clone(b)
		a[i] ^= 1
		cases = append(cases, a)
	}
	for _, pieces := range [][][]byte{
		{p, t}, {p, id}, {p, pl, pl}, {p, pl, id}, {p, pl, chunk("tRNS", nil)}, {p, pl, chunk("tRNS", make([]byte, 257))},
		{p, chunk("tEXt", make([]byte, 9001)), pl, t}, {p, chunk("PLTE", make([]byte, 15)), t},
		{p, pl, chunk("IEND", nil)}, {p, pl, chunk("tEXt", nil), t},
	} {
		cases = append(cases, bytes.Join(pieces, nil))
	}
	return cases
}

func record(out *bytes.Buffer, v uint32) { binary.Write(out, binary.BigEndian, v) }

func analyze(out *bytes.Buffer, raw []byte) {
	r := bytes.NewReader(raw)
	cfg, err := png.DecodeConfig(r)
	if err != nil {
		out.WriteByte(0)
		return
	}
	out.WriteByte(1)
	record(out, uint32(r.Len()))
	record(out, uint32(cfg.Width))
	record(out, uint32(cfg.Height))
	var pal color.Palette
	switch m := cfg.ColorModel.(type) {
	case color.Palette:
		out.WriteString("Palette")
		pal = m
	default:
		name := map[color.Model]string{color.GrayModel: "Gray", color.Gray16Model: "Gray16", color.RGBAModel: "RGBA", color.RGBA64Model: "RGBA64", color.NRGBAModel: "NRGBA", color.NRGBA64Model: "NRGBA64"}[m]
		if name == "" {
			panic("model")
		}
		out.WriteString(name)
	}
	record(out, uint32(len(pal)))
	for _, c := range pal {
		r, g, b, a := c.RGBA()
		record(out, r)
		record(out, g)
		record(out, b)
		record(out, a)
	}
}

func main() {
	var input, out bytes.Buffer
	cases := examples()
	for _, v := range cases {
		record(&input, uint32(len(v)))
		input.Write(v)
		analyze(&out, v)
	}
	if os.WriteFile(base+"cases.bin", input.Bytes(), 0600) != nil || os.WriteFile(base+"want.bin", out.Bytes(), 0600) != nil {
		panic("write")
	}
	fmt.Println(len(cases), "headers", out.Len(), "bytes")
}
