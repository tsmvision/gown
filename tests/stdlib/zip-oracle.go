//go:build ignore

// Copyright 2010 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/archive/zip/reader_test.go.
// See src/slices/LICENSE and PATENTS.
package main

import (
	"archive/zip"
	"bytes"
	"compress/flate"
	"encoding/base64"
	"encoding/binary"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"strings"
)

var input, want bytes.Buffer
var archives, members int
var outcomes [5]int

func must(err error) {
	if err != nil {
		panic(err)
	}
}

func word(v uint32) { must(binary.Write(&want, binary.LittleEndian, v)) }
func block(p []byte) {
	word(uint32(len(p)))
	want.Write(p)
}

func status(err error) {
	var kind uint32
	switch {
	case err == nil:
	case errors.Is(err, zip.ErrFormat):
		kind = 1
	case errors.Is(err, zip.ErrAlgorithm):
		kind = 2
	case errors.Is(err, zip.ErrChecksum):
		kind = 3
	case errors.Is(err, io.ErrUnexpectedEOF):
		kind = 4
	default:
		panic(err)
	}
	word(kind)
	outcomes[kind]++
}

func visit(data []byte) {
	archives++
	must(binary.Write(&input, binary.LittleEndian, uint32(len(data))))
	input.Write(data)
	r, err := zip.NewReader(bytes.NewReader(data), int64(len(data)))
	status(err)
	if err != nil {
		return
	}
	block([]byte(r.Comment))
	word(uint32(len(r.File)))
	for _, f := range r.File {
		members++
		block([]byte(f.Name))
		block([]byte(f.Comment))
		block(f.Extra)
		for _, n := range []uint16{f.CreatorVersion, f.ReaderVersion, f.Flags, f.Method, f.ModifiedTime, f.ModifiedDate} {
			word(uint32(n))
		}
		word(f.CRC32)
		word(f.CompressedSize)
		word(f.UncompressedSize)
		word(uint32(f.CompressedSize64))
		word(uint32(f.UncompressedSize64))
		word(f.ExternalAttrs)
		offset, err := f.DataOffset()
		must(err)
		word(uint32(offset))
		raw, err := f.OpenRaw()
		must(err)
		p, err := io.ReadAll(raw)
		must(err)
		block(p)
		stream, err := f.Open()
		status(err)
		if err != nil {
			continue
		}
		body, err := io.ReadAll(stream)
		status(err)
		block(body)
		must(stream.Close())
	}
}

func generate(method uint16, level, n, pattern int) []byte {
	var b bytes.Buffer
	w := zip.NewWriter(&b)
	if method == zip.Deflate {
		w.RegisterCompressor(zip.Deflate, func(dst io.Writer) (io.WriteCloser, error) { return flate.NewWriter(dst, level) })
	}
	must(w.SetComment("archive π"))
	_, err := w.Create("folder/")
	must(err)
	file, err := w.CreateHeader(&zip.FileHeader{Name: "folder/data-λ", Method: method, Comment: "file π"})
	must(err)
	body := make([]byte, n)
	x := uint32(17)
	for i := range body {
		x = x*1664525 + 1013904223
		if pattern == 0 {
			body[i] = byte(i % 61)
		} else {
			body[i] = byte(x >> 24)
		}
	}
	_, err = file.Write(body)
	must(err)
	must(w.Close())
	return b.Bytes()
}

func upstream(args ...string) []byte {
	cmd := exec.Command("git", append([]string{"-C", "target/go"}, args...)...)
	p, err := cmd.Output()
	must(err)
	return p
}

func main() {
	const path = "go1.27.5:src/archive/zip/testdata/"
	for _, name := range strings.Fields(string(upstream("ls-tree", "--name-only", path))) {
		if strings.HasSuffix(name, ".zip") {
			visit(upstream("show", path+name))
		}
		if strings.HasSuffix(name, ".zip.base64") {
			p, err := base64.StdEncoding.DecodeString(strings.TrimSpace(string(upstream("show", path+name))))
			must(err)
			visit(p)
		}
	}
	for _, n := range []int{0, 1, 2, 511, 512, 513, 4096, 32767, 32768, 32769, 65537} {
		for pattern := 0; pattern < 2; pattern++ {
			visit(generate(zip.Store, 0, n, pattern))
			for _, level := range []int{-2, -1, 0, 1, 9} {
				visit(generate(zip.Deflate, level, n, pattern))
			}
		}
	}
	var empty bytes.Buffer
	w := zip.NewWriter(&empty)
	must(w.SetComment(strings.Repeat("x", 65535)))
	must(w.Close())
	visit(empty.Bytes())
	sample := generate(zip.Store, 0, 23, 0)
	for i := 0; i < len(sample); i++ {
		visit(sample[:i])
	}
	cd := bytes.LastIndex(sample, []byte("PK\x01\x02"))
	desc := bytes.LastIndex(sample, []byte("PK\x07\x08"))
	for _, i := range []int{cd + 10, cd + 16, desc + 4, desc - 1} {
		p := bytes.Clone(sample)
		p[i] ^= 1
		visit(p)
	}
	const base = "target/stdlib-research/zip/"
	must(os.WriteFile(base+"cases.bin", input.Bytes(), 0600))
	must(os.WriteFile(base+"want.bin", want.Bytes(), 0600))
	fmt.Println(archives, members, want.Len(), outcomes)
}
