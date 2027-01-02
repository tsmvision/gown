//go:build ignore

// Check Gown DEFLATE, zlib and gzip streams with the pinned Go decoder.
package main

import (
	"bytes"
	"compress/flate"
	"compress/gzip"
	"compress/zlib"
	"encoding/binary"
	"fmt"
	"io"
	"os"
)

func loadFile(name string) *bytes.Reader {
	data, err := os.ReadFile(name)
	if err != nil {
		panic(err)
	}
	return bytes.NewReader(data)
}

func next(r *bytes.Reader) []byte {
	var n uint32
	if err := binary.Read(r, binary.LittleEndian, &n); err != nil {
		panic(err)
	}
	if int64(n) > int64(r.Len()) {
		panic("truncated vector")
	}
	out := make([]byte, n)
	if _, err := io.ReadFull(r, out); err != nil {
		panic(err)
	}
	return out
}

func main() {
	base := "target/stdlib-research/"
	in, out := "flate", "compressor"
	if len(os.Args) == 2 && (os.Args[1] == "zlib" || os.Args[1] == "gzip") {
		in, out = os.Args[1], os.Args[1]
	} else if len(os.Args) != 1 {
		panic("expected no argument, zlib or gzip")
	}
	cases := loadFile(base + in + "/vectors.bin")
	output := loadFile(base + out + "/result.bin")
	for i := 0; i < 792; i++ {
		dict := next(cases)
		reference := next(cases)
		src := next(cases)
		encoded := next(output)
		wire := bytes.NewReader(encoded)
		var r io.ReadCloser
		if in == "zlib" {
			size := 2
			if len(dict) > 0 {
				size += 4
			}
			if len(encoded) < size+4 || !bytes.Equal(reference[:size], encoded[:size]) ||
				!bytes.Equal(reference[len(reference)-4:], encoded[len(encoded)-4:]) {
				panic(fmt.Sprintf("case %d: zlib header or trailer mismatch", i))
			}
			var err error
			r, err = zlib.NewReaderDict(wire, dict)
			if err != nil {
				panic(err)
			}
		} else if in == "gzip" {
			if len(encoded) < 18 || len(dict) == 0 && !bytes.Equal(reference[:10], encoded[:10]) ||
				!bytes.Equal(reference[len(reference)-8:], encoded[len(encoded)-8:]) {
				panic(fmt.Sprintf("case %d: gzip header or trailer mismatch", i))
			}
			z, err := gzip.NewReader(wire)
			if err != nil {
				panic(err)
			}
			z.Multistream(false)
			r = z
		} else {
			r = flate.NewReaderDict(wire, dict)
		}
		p, err := io.ReadAll(r)
		if err != nil || r.Close() != nil || wire.Len() != 0 || !bytes.Equal(p, src) {
			panic(fmt.Sprintf("case %d, level %d, input %d, decoded %d, error %v", i, i/66-2, len(src), len(p), err))
		}
	}
	if output.Len() != 0 || cases.Len() != 0 {
		panic("trailing corpus data")
	}
	fmt.Println(792)
}
