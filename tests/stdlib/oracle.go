// Run with the pinned Go version to verify the expected output for examples/stdlib.gown.
package main

import (
	"fmt"
	"hash/adler32"
	"hash/crc32"
	wide "hash/crc64"
	"io/ioutil"
	"math"
	"math/bits"
	"os"
	"sort"
	"unicode/utf16"
)

func above(i int) bool { return i >= 7 }
func cmp(i int) int    { return 5 - i }

func main() {
	nums := []int{34, 8, -1, 8}
	sort.Ints(nums)
	if sort.IntsAreSorted(nums) {
		fmt.Println(sort.SearchInts(nums, 8))
	}
	fmt.Println(sort.Search(14, above))
	at, found := sort.Find(12, cmp)
	if found {
		fmt.Println(at)
	}
	raw := []rune{65536, 128578, 1114111, 55296, -1}
	units := utf16.Encode(raw)
	back := utf16.Decode(units)
	for _, r := range back {
		fmt.Println(r)
	}
	abc := []byte{97, 98, 99}
	fmt.Println(adler32.Checksum(abc))
	fmt.Println(crc32.ChecksumIEEE(abc))
	cast := crc32.MakeTable(crc32.Castagnoli)
	first := crc32.Update(0, cast, abc[:1])
	fmt.Println(crc32.Update(first, cast, abc[1:]))
	ecma := wide.MakeTable(wide.ECMA)
	fmt.Println(wide.Checksum(abc, ecma))
	_, err := ioutil.ReadFile("missing-for-gown-stdlib-probe/nonexistent")
	if os.IsNotExist(err) {
		fmt.Println("missing")
	}
	fmt.Println(bits.OnesCount64(uint64(18446744073709551615)))
	fmt.Println(bits.TrailingZeros32(128))
	fmt.Println(bits.RotateLeft8(1, -1))
	fmt.Println(bits.Reverse64(1))
	h, l := bits.Mul64(18446744073709551615, 18446744073709551615)
	fmt.Println(h)
	fmt.Println(l)
	fmt.Println(math.Float64bits(math.Copysign(0.0, -1.0)))
	fmt.Println(math.Float32bits(math.Float32frombits(2147483648)))
	fmt.Println(math.RoundToEven(-2.5))
	fmt.Println(math.Floor(-2.5))
	fmt.Println(math.Ceil(-2.5))
	frac, ex := math.Frexp(math.Float64frombits(1))
	fmt.Println(math.Float64bits(math.Ldexp(frac, ex)))
	fmt.Println(math.Float64bits(math.Nextafter(0.0, 1.0)))
	if math.IsNaN(math.NaN()) && math.IsInf(math.Inf(-1), -1) {
		fmt.Println("ok")
	}
}
