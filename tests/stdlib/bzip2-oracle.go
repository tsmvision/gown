//go:build ignore

// Record the pinned Go decoder's output, including data before an error.
package main

import (
	"bytes"
	"compress/bzip2"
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

func main() {
	for i := 0; ; i++ {
		var size uint32
		err := binary.Read(os.Stdin, binary.LittleEndian, &size)
		if err == io.EOF {
			if i != 344 {
				panic("unexpected corpus size")
			}
			return
		}
		must(err)
		wire := make([]byte, size)
		_, err = io.ReadFull(os.Stdin, wire)
		must(err)
		p, err := io.ReadAll(bzip2.NewReader(bytes.NewReader(wire)))
		if (err != nil) != (i >= 8 && i < 12 || i >= 15 && i < 67) {
			panic("unexpected Go decoder result")
		}
		emit(wire)
		emit(p)
		var status string
		if err != nil {
			status = err.Error()
		}
		emit([]byte(status))
	}
}
