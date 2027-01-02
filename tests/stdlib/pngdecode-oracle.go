//go:build ignore

// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/image/png/reader_test.go.
// See src/slices/LICENSE and PATENTS.
package main

import (
	"bytes"
	"compress/zlib"
	"encoding/binary"
	"fmt"
	"hash/crc32"
	"image/png"
	"io/fs"
	"os"
	"path/filepath"
)

const base = "target/stdlib-research/pngdecode/"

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

func compressed(data []byte) []byte {
	var b bytes.Buffer
	w := zlib.NewWriter(&b)
	if _, err := w.Write(data); err != nil {
		panic(err)
	}
	if err := w.Close(); err != nil {
		panic(err)
	}
	return b.Bytes()
}

func file(h []byte, parts ...[]byte) []byte {
	p := bytes.Clone(h)
	for _, b := range parts {
		p = append(p, chunk("IDAT", b)...)
	}
	return append(p, chunk("IEND", nil)...)
}

func examples() [][]byte {
	cases := corpus()
	for _, format := range [][3]byte{{1, 0, 1}, {2, 0, 1}, {4, 0, 1}, {8, 0, 1}, {16, 0, 1}, {8, 2, 3}, {16, 2, 3}, {1, 3, 1}, {2, 3, 1}, {4, 3, 1}, {8, 3, 1}, {8, 4, 2}, {16, 4, 2}, {8, 6, 4}, {16, 6, 4}} {
		depth, kind, channels := format[0], format[1], format[2]
		h := header(13, 10, depth, kind, 0)
		if kind == 3 {
			h = append(h, chunk("PLTE", []byte{23, 14, 9, 255, 221, 51})...)
		}
		var raw []byte
		for y := 0; y < 10; y++ {
			raw = append(raw, byte(y%5))
			for i := 0; i < (13*int(depth)*int(channels)+7)/8; i++ {
				raw = append(raw, byte((y*29+i*7)*(i+y)))
			}
		}
		z := compressed(raw)
		cases = append(cases, file(h, z), file(h, z[:1], nil, z[1:len(z)-1], z[len(z)-1:]))
		var tr []byte
		switch kind {
		case 0:
			tr = []byte{0, 0}
		case 2:
			tr = bytes.Clone(raw[1:7])
			if depth == 8 {
				tr = []byte{0, raw[1], 0, raw[2], 0, raw[3]}
			}
		case 3:
			tr = []byte{0, 82, 207}
		}
		if tr != nil {
			cases = append(cases, file(append(h, chunk("tRNS", tr)...), z))
		}
	}
	h := header(1, 2, 8, 0, 0)
	good := compressed([]byte{0, 40, 2, 70})
	wire := file(h, good)
	for i := 0; i < len(wire); i++ {
		cases = append(cases, wire[:i])
	}
	for _, raw := range [][]byte{nil, {0}, {2, 0}, {0, 1, 5, 128}, {0, 1, 0, 2, 0}, {6, 1, 2, 3}} {
		cases = append(cases, file(h, compressed(raw)))
	}
	cases = append(cases, file(h, nil, good, nil), file(h, good, []byte{42}), file(h, append(bytes.Clone(good), 42)), file(h, good[:len(good)-1]), append(bytes.Clone(wire), 42, 43))
	bad := bytes.Clone(good)
	bad[len(bad)-1] ^= 3
	cases = append(cases, file(h, bad), file(h), file(h, []byte{0}))
	for _, i := range []int{30, 41, 47, len(wire) - 13, len(wire) - 1} {
		a := bytes.Clone(wire)
		a[i] ^= 1
		cases = append(cases, a)
	}
	for _, n := range []int{4095, 4096, 4097, 8192} {
		payload := append(bytes.Clone(good), make([]byte, n-len(good))...)
		cases = append(cases, file(h, payload))
	}
	for _, split := range []int{2, len(good)} {
		cases = append(cases, bytes.Join([][]byte{h, chunk("IDAT", good[:split]), chunk("tEXt", []byte("note")), chunk("IDAT", good[split:]), chunk("IEND", nil)}, nil))
	}
	for _, size := range [][2]int{{1, 1}, {1, 2}, {2, 1}, {3, 4}, {7, 9}, {15, 2}} {
		a, b := size[0], size[1]
		var raw []byte
		for _, scan := range [][4]int{{8, 8, 0, 0}, {8, 8, 4, 0}, {4, 8, 0, 4}, {4, 4, 2, 0}, {2, 4, 0, 2}, {2, 2, 1, 0}, {1, 2, 0, 1}} {
			if a <= scan[2] {
				continue
			}
			for y := scan[3]; y < b; y += scan[1] {
				raw = append(raw, 0)
				for x := scan[2]; x < a; x += scan[0] {
					raw = append(raw, byte(1+17*y+x))
				}
			}
		}
		cases = append(cases, file(header(uint32(a), uint32(b), 8, 0, 1), compressed(raw)))
	}
	return cases
}

func record(out *bytes.Buffer, v uint32) { binary.Write(out, binary.BigEndian, v) }

func analyze(out *bytes.Buffer, raw []byte) bool {
	r := bytes.NewReader(raw)
	p, err := png.Decode(r)
	if err != nil {
		out.WriteByte(0)
		return false
	}
	out.WriteByte(1)
	record(out, uint32(r.Len()))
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
