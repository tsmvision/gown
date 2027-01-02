// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/compress/flate/deflate_test.go and reader_test.go
// and the zlib and gzip writer tests in the same release.
// See src/slices/LICENSE and PATENTS.

//go:build ignore

// Emit length-prefixed dictionary, compressed bytes and original bytes.
package main

import (
	"bytes"
	"compress/flate"
	"compress/gzip"
	"compress/zlib"
	"encoding/binary"
	"io"
	"os"
)

func must(err error) {
	if err != nil {
		panic(err)
	}
}

func emit(p []byte) {
	must(binary.Write(os.Stdout, binary.LittleEndian, uint32(len(p))))
	n, err := os.Stdout.Write(p)
	must(err)
	if n != len(p) {
		panic(io.ErrShortWrite)
	}
}

type compressor interface {
	io.WriteCloser
	Flush() error
}

func newWriter(dst io.Writer, level int, dict []byte) (compressor, error) {
	if len(os.Args) == 1 {
		return flate.NewWriterDict(dst, level, dict)
	}
	if len(os.Args) == 2 && os.Args[1] == "zlib" {
		return zlib.NewWriterLevelDict(dst, level, dict)
	}
	if len(os.Args) == 2 && os.Args[1] == "gzip" {
		// In the second half of each level, prepend an empty member
		// with optional Latin-1 strings and a long extra field.
		if len(dict) != 0 {
			prefix, err := gzip.NewWriterLevel(dst, level)
			must(err)
			prefix.Name = "café.dat"
			prefix.Comment = "déjà vu"
			prefix.Extra = dict
			must(prefix.Close())
		}
		return gzip.NewWriterLevel(dst, level)
	}
	panic("expected no argument, zlib or gzip")
}

func main() {
	dictionary := bytes.Repeat([]byte("go1.27.5 flate dictionary\x00"), 1400)
	seed := uint64(7)
	for level := flate.HuffmanOnly; level <= flate.BestCompression; level++ {
		for _, dict := range [][]byte{nil, dictionary} {
			for _, n := range []int{0, 1, 2, 3, 10, 257, 4095, 4096, 32767, 32769, 100003} {
				p := make([]byte, n)
				for kind := 0; kind < 3; kind++ {
					for i := range p {
						seed = seed * 48271 % 2147483647
						switch kind {
						case 0:
							p[i] = dictionary[i%len(dictionary)]
						case 1:
							p[i] = byte(seed >> 9)
						case 2:
							p[i] = byte(seed & 7)
						}
					}
					var wire bytes.Buffer
					w, err := newWriter(&wire, level, dict)
					must(err)
					_, err = w.Write(p[:n/3])
					must(err)
					if kind == 2 {
						must(w.Flush())
					}
					_, err = w.Write(p[n/3:])
					must(err)
					must(w.Close())
					emit(dict)
					emit(wire.Bytes())
					emit(p)
				}
			}
		}
	}
}
