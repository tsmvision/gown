# Copyright 2011 The Go Authors. All rights reserved.
# Use of this source code is governed by a BSD-style license.
# Adapted from go1.27.5 src/compress/bzip2/bzip2_test.go.
# See src/slices/LICENSE and PATENTS.
"""Generate a bzip2 corpus from the pinned Go files and Python's compressor."""
import base64
import bz2
import random
import struct
import subprocess
import sys


def reference(name):
    path = "go1.27.5:src/compress/bzip2/testdata/" + name
    return subprocess.check_output(["git", "-C", sys.argv[1], "show", path])


def emit(wire):
    sys.stdout.buffer.write(struct.pack("<I", len(wire)))
    sys.stdout.buffer.write(wire)


def main():
    hello = bytes.fromhex("425a68393141592653594eece83600000251800010400006449080200031064c4101a7a9a580bb9431f8bb9229c28482776741b0")
    emit(hello)
    emit(hello * 2)
    emit(bytes.fromhex("425a6839314159265359b5aa5098000000600040000004200021008283177245385090b5aa5098"))
    emit(bytes.fromhex("425a683931415926535938571ce50008084000c0040008200030cc0529a60806c4201e2ee48a70a12070ae39ca"))
    emit(reference("pass-random1.bz2"))
    emit(reference("pass-random2.bz2"))
    emit(bytes.fromhex(
        "425a6839314159265359d992d0f60000137dfe84020310091c1e280e100e0428"
        "01099210094806c0110002e70806402000546034000034000000f28300000320"
        "00d3403264049270eb7a9280d308ca06ad28f6981bee1bf8160727c7364510d7"
        "3a1e123083421b63f031f63993a0f40051fbf177245385090d992d0f60"
    ))
    emit(reference("pass-sawtooth.bz2"))
    emit(base64.b64decode(reference("fail-issue5747.bz2.base64")))
    emit(bytes.fromhex("425a68393141592653594eece83600000251800010400006449080200031064c4101a7a9a580bb943117724538509000000000"))
    emit(bytes.fromhex("425a683131415926535936dc55330063ffc0006000200020a40830008b0008b8bb9229c28481b6e2a998"))
    emit(bytes.fromhex("425a6836314159265359b1f7404b000000400040002000217d184682ee48a70a12163ee80960"))
    for name in ("e.txt.bz2", "Isaac.Newton-Opticks.txt.bz2", "random.data.bz2"):
        emit(reference(name))
    for index in range(len(hello)):
        emit(hello[:index])
    rng = random.Random(713)
    for level in range(1, 10):
        for n in (0, 1, 3, 4, 5, 255, 256, 257, 4097, 100003):
            emit(bz2.compress(bytes(n), compresslevel=level))
            emit(bz2.compress((bytes(range(256)) * (n // 256 + 1))[:n], compresslevel=level))
            emit(bz2.compress(bytes(rng.randrange(256) for _ in range(n)), compresslevel=level))
    for n in (99981, 200001, 900123):
        raw = bytes(rng.randrange(256) for _ in range(n))
        emit(bz2.compress(raw, compresslevel=1))
        emit(bz2.compress(raw, compresslevel=9))
    emit(bz2.compress(b"abc", 1) + bz2.compress(b"def", 9))


if __name__ == "__main__":
    main()
