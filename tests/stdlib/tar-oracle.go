// Differential driver for go1.27.5 src/archive/tar/reader.go and writer.go.
package main

import (
	"archive/tar"
	"bytes"
	"fmt"
	"io"
	"os"
	"strings"
	"time"
)

func must(err error) {
	if err != nil {
		panic(err)
	}
}

func entry(i int) []byte {
	n := []int{0, 1, 3, 510, 511, 512, 513, 1023, 1024, 1025, 4097, 8193}[i%12]
	name := []string{"", "data", strings.Repeat("x", 100), strings.Repeat("d", 155) + "/" + strings.Repeat("y", 100), "folder/" + strings.Repeat("x", 95), "a/b/" + strings.Repeat("c", 98)}[i/12%6]
	flag := byte('0' + i/72)
	if flag >= '1' && flag <= '6' {
		n = 0
	}
	h := &tar.Header{Name: name, Typeflag: flag, Size: int64(n), Mode: int64(0600 + i), Uid: i * 3, Gid: 2097151 - i, Uname: "user", Gname: "group", ModTime: time.Unix(int64(i)*47001, 0), Devmajor: int64(i), Devminor: 8, Format: tar.FormatUSTAR}
	if flag == '1' || flag == '2' {
		h.Linkname = "target"
	}
	body := make([]byte, n)
	for j := range body {
		body[j] = byte(i + j*7)
	}
	var buf bytes.Buffer
	w := tar.NewWriter(&buf)
	must(w.WriteHeader(h))
	_, err := w.Write(body)
	must(err)
	must(w.Close())
	r := tar.NewReader(bytes.NewReader(buf.Bytes()))
	hdr, err := r.Next()
	must(err)
	out, err := io.ReadAll(r)
	must(err)
	_, err = r.Next()
	if err != io.EOF || !bytes.Equal(body, out) || hdr.Name != name || hdr.Format != tar.FormatUSTAR {
		panic(i)
	}
	return buf.Bytes()
}

func status(wire []byte, skip bool) byte {
	r := tar.NewReader(bytes.NewReader(wire))
	_, err := r.Next()
	if err == nil && !skip {
		_, err = io.ReadAll(r)
	}
	if err == nil {
		_, err = r.Next()
	}
	switch err {
	case io.EOF:
		return 1
	case io.ErrUnexpectedEOF:
		return 2
	case tar.ErrHeader:
		return 3
	default:
		panic(err)
	}
}

func main() {
	var corpus bytes.Buffer
	for i := 0; i < 576; i++ {
		corpus.Write(entry(i))
	}
	wire := entry(2)
	for n := 0; n <= len(wire); n++ {
		corpus.WriteByte(status(wire[:n], false))
		corpus.WriteByte(status(wire[:n], true))
	}
	for n := 0; n < 512; n++ {
		wire[n] ^= 1
		corpus.WriteByte(status(wire, false))
		wire[n] ^= 1
	}
	must(os.WriteFile("target/stdlib-research/tar/expected.bin", corpus.Bytes(), 0600))
	fmt.Println(corpus.Len())
}
