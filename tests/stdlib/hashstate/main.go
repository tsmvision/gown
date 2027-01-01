// Compare these ten states with the save calls in tests/pass/go-encoding.gown.
package main

import (
	"encoding"
	"fmt"
	"hash"
	"hash/adler32"
	"hash/crc32"
	"hash/crc64"
	"hash/fnv"
)

func main() {
	for _, h := range []hash.Hash{
		adler32.New(), crc32.NewIEEE(), crc32.New(crc32.MakeTable(crc32.Castagnoli)),
		crc64.New(crc64.MakeTable(crc64.ECMA)), fnv.New32(), fnv.New32a(),
		fnv.New64(), fnv.New64a(), fnv.New128(), fnv.New128a(),
	} {
		if _, err := h.Write([]byte("abc")); err != nil {
			panic(err)
		}
		b, err := h.(encoding.BinaryMarshaler).MarshalBinary()
		if err != nil {
			panic(err)
		}
		fmt.Printf("%x\n", b)
	}
}
