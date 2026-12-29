package sample

import "bytes"

func Snapshot() []byte {
	var b bytes.Buffer
	b.WriteString("ok")
	saved := bytes.Clone(b.Bytes())
	b.Reset()
	return saved
}
