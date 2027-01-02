//go:build ignore

// Check Gown DEFLATE streams with the pinned Go decoder.
package main

import (
	"bytes"
	"compress/flate"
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
	cases := loadFile("target/stdlib-research/flate/vectors.bin")
	output := loadFile("target/stdlib-research/compressor/result.bin")
	for i := 0; i < 792; i++ {
		dict := next(cases)
		next(cases)
		src := next(cases)
		wire := bytes.NewReader(next(output))
		r := flate.NewReaderDict(wire, dict)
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
