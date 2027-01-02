//go:build ignore

// Compare the Gown writer with archive/zip from the pinned Go toolchain.
// Stored and directory-only archives must match byte for byte. Valid
// DEFLATE encoders can choose different blocks for the same contents.
package main

import (
	"archive/zip"
	"bytes"
	"encoding/binary"
	"fmt"
	"io"
	"os"
	"reflect"
	"strings"
)

func must(err error) {
	if err != nil {
		panic(err)
	}
}
func word(src *bytes.Reader) int {
	var n uint32
	must(binary.Read(src, binary.LittleEndian, &n))
	return int(n)
}
func block(src *bytes.Reader) []byte {
	n := word(src)
	if n > src.Len() {
		panic("short archive")
	}
	data := make([]byte, n)
	_, err := io.ReadFull(src, data)
	must(err)
	return data
}
func content(size, seed int) []byte {
	p := make([]byte, size)
	v := int64(seed)
	for i := range p {
		v = v * 48271 % 2147483647
		p[i] = byte(v)
		if seed%3 == 0 {
			p[i] = byte(i % 17)
		}
	}
	return p
}
func archive(size, seed, method int) []byte {
	var buf bytes.Buffer
	buf.WriteString(strings.Repeat("p", seed%11))
	w := zip.NewWriter(&buf)
	w.SetOffset(int64(buf.Len()))
	must(w.SetComment("archive π"))
	_, err := w.Create("sub/")
	must(err)
	file, err := w.CreateHeader(&zip.FileHeader{Name: "sub/hello-世界", Comment: "entry!", Method: uint16(method), CreatorVersion: 768, ModifiedTime: 33, ModifiedDate: 14867, ExternalAttrs: 3, Extra: []byte{7, 7, 1, 0, 23}})
	must(err)
	_, err = file.Write(content(size, seed))
	must(err)
	if seed%2 == 0 {
		must(w.Flush())
	}
	next, err := w.CreateHeader(&zip.FileHeader{Name: "second.txt", Method: zip.Store})
	must(err)
	_, err = io.WriteString(next, "end")
	must(err)
	must(w.Close())
	return buf.Bytes()
}
func read(p []byte) *zip.Reader {
	r, err := zip.NewReader(bytes.NewReader(p), int64(len(p)))
	must(err)
	return r
}
func open(f *zip.File) []byte {
	r, err := f.Open()
	must(err)
	body, err := io.ReadAll(r)
	must(err)
	must(r.Close())
	return body
}
func compare(got, want []byte, method int) {
	if method == int(zip.Store) && !bytes.Equal(got, want) {
		panic("stored bytes differ")
	}
	a, b := read(got), read(want)
	if a.Comment != b.Comment || len(a.File) != 3 || len(b.File) != 3 {
		panic("directory")
	}
	for i, x := range a.File {
		y := b.File[i]
		if !bytes.Equal(open(x), open(y)) {
			panic("payload")
		}
		hx, hy := x.FileHeader, y.FileHeader
		if hx.Method == zip.Deflate {
			hx.CompressedSize = hy.CompressedSize
			hx.CompressedSize64 = hy.CompressedSize64
		}
		if !reflect.DeepEqual(hx, hy) {
			panic(fmt.Sprintf("metadata %+v vs %+v", hx, hy))
		}
	}
}
func main() {
	data, err := os.ReadFile("target/zip-writer.bin")
	must(err)
	src := bytes.NewReader(data)
	n := word(src)
	if n != 112 {
		panic("missing cases")
	}
	stored := 0
	for i := 0; i < n; i++ {
		size, seed, method := word(src), word(src), word(src)
		if method == int(zip.Store) {
			stored++
		}
		compare(block(src), archive(size, seed, method), method)
	}
	var b bytes.Buffer
	w := zip.NewWriter(&b)
	for i := 0; i < 65536; i++ {
		_, err := w.Create("folder/")
		must(err)
	}
	must(w.Close())
	wide := block(src)
	if !bytes.Equal(wide, b.Bytes()) || len(read(wide).File) != 65536 {
		panic("ZIP64")
	}
	if stored != 56 || src.Len() != 0 {
		panic("invalid cases")
	}
	fmt.Printf("%d archives, %d stored, %d DEFLATE, plus 65536 ZIP64 members, %d comparison bytes\n", n, stored, n-stored, len(data))
}
