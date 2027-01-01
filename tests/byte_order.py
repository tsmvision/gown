"""Compare unaligned Gown word reads with independent unsigned conversions."""
from itertools import product
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from memory import instrument

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
ORDERS = ("LittleEndian", "BigEndian")
EDGES = (0, 1, 127, 128, 254, 255)
HEADER = """package main
import wire "encoding/binary"
extern "C" { func external_bound(n int) int }
"""


def execute(directory, source, expected, trap=False, allocations=1, watch=0, header=HEADER, resizes=0):
    path, ir, exe = [directory / name for name in ("word.gown", "word.ll", "word")]
    path.write_text(header + source)
    subprocess.run([CLI, "check", path], check=True, timeout=20)
    code = subprocess.check_output([CLI, "emit-llvm", path, "--allocator", "external"],
                                   text=True, timeout=20)
    ir.write_text(instrument(code))
    flags = [f"-DGOWN_TEST_TRAP_BYTES={watch}"] if watch else []
    counts = f"acquired={allocations} released={0 if trap else allocations} resized={resizes}"
    for opt in ("-O0", "-O2"):
        subprocess.run([CLANG, opt, *flags, "-Wno-override-module", ir, ROOT / "tests/memory.c", "-o", exe],
                       check=True, timeout=30)
        run = subprocess.run([exe], text=True, capture_output=True, timeout=10)
        rows = run.stdout.splitlines()
        if run.returncode != (77 if trap else 0) or rows[-1:] != [counts]:
            raise SystemExit(f"{opt} expected trap={trap}, {counts}, got "
                             f"{run.returncode}, {rows[-1:]}, {run.stderr}")
        if len(rows) != len(expected) + 1:
            raise SystemExit(f"{opt} got {len(rows)-1} results, expected {len(expected)}")
        for i, want in enumerate(expected):
            if rows[i] != str(want):
                raise SystemExit(f"{opt} result {i}: expected {want}, got {rows[i]}")


def values(directory):
    # The surrounding bytes stay nonzero. Every word is read from a nested view
    # with room for extra bytes beyond its declared length.
    source = """
func edge(n int) int {
""" + "".join(f"    if n == {i} {{ return {v} }}\n" for i, v in enumerate(EDGES)) + """
    return 0
}

func report(p &[]byte, offset, size int) {
    outer := p[1:len(p)-1]
    view := outer[offset:offset+size]
    if len(view) < 4 { println(-1); return }
    println(int(wire.LittleEndian.Uint32(view)))
    println(int(wire.BigEndian.Uint32(view)))
}

func main() {
    data := []byte{77, 88, 99, 11, 22, 33, 44, 55, 66, 77, 88, 99}
    for i := 0; i < 4; i++ {
        report(data, i, external_bound(i))
    }
    for i := 0; i < WORDS; i++ {
        start := 1 + i%4
        data[start] = edge(i / RADIX / RADIX / RADIX)
        data[start+1] = edge(i / RADIX / RADIX % RADIX)
        data[start+2] = edge(i / RADIX % RADIX)
        data[start+3] = edge(i % RADIX)
        report(data, start-1, 4 + i%3)
    }
    for i := 0; i < 256; i++ {
        for j := 0; j < 4; j++ {
            data[2] = 18
            data[3] = 52
            data[4] = 86
            data[5] = 120
            data[2+j] = i
            report(data, 1, 4)
        }
    }
}
"""
    words = [bytes(row) for row in product(EDGES, repeat=4)]
    source = source.replace("WORDS", str(len(words))).replace("RADIX", str(len(EDGES)))
    for value, slot in product(range(256), range(4)):
        buf = bytearray.fromhex("12345678")
        buf[slot] = value
        words.append(bytes(buf))
    expected = [-1] * 4
    expected.extend(int.from_bytes(word, order) for word in words for order in ("little", "big"))
    execute(directory, source, expected)
    return len(words)


def reject(path, line, column, message, detail=""):
    prefix = f"{path}:{line}:{column}: {message}"
    reports = []
    for action in ("check", "emit-llvm"):
        run = subprocess.run([CLI, action, path], capture_output=True, text=True, timeout=10)
        if (run.returncode != 1 or run.stdout or
                not run.stderr.startswith(prefix) or detail not in run.stderr):
            raise SystemExit(f"{action} expected {prefix} {detail}, got {run}")
        reports.append(run.stderr)
    if reports[0] != reports[1]:
        raise SystemExit(f"compiler diagnostics differ for {path.read_text()}")


def short_inputs(directory):
    path = directory / "short.gown"
    for order, size in product(ORDERS, range(4)):
        call = f"wire.{order}.Uint32(view)"
        source = f"""func main() {{
    packet := make([]byte, 8, 13)
    outer := packet[1:7]
    view := outer[1:1+external_bound({size})]
    println(len(view))
    {call}
}}
"""
        # Printing the length distinguishes a valid short slice from a slice
        # construction failure. Discarding the word must still run the guard.
        execute(directory, source, [size], trap=True)
        static = HEADER + source.replace(f"external_bound({size})", str(size))
        line = static[:static.index(call)].count("\n") + 1
        column = static.splitlines()[line - 1].index("view") + 1
        path.write_text(static)
        reject(path, line, column, "E104:",
               f"requires 4 bytes, input has at most {size}")
        path.write_text(static.replace(f"outer[1:1+{size}]", "outer[1:5]"))
        subprocess.run([CLI, "check", path], check=True, timeout=10)


def known_words(directory):
    path = directory / "known.gown"
    functions, calls, expected = [], [], []
    allocations = 0
    packets = (bytes.fromhex("1800000000ffffffff040510"),
               bytes.fromhex("7f018020fe1102ff03008108"))
    for raw, kind, offset, order in product(packets, ("literal", "sparse", "copy"),
                                             range(7), ORDERS):
        literal = "[]byte{" + ",".join(map(str, raw)) + "}"
        if kind == "literal":
            body = [f"packet := {literal}"]
        else:
            body = [f"packet := make([]byte, {len(raw)})"]
            if kind == "sparse":
                body.extend(f"packet[{i}] = {v}" for i, v in enumerate(raw) if v)
            else:
                body += [f"src := {literal}", "copy(&mut packet[1:11], src[1:11])",
                         f"src[{offset+1}] = 42"]
                allocations += 1
        allocations += 1
        data = raw[1:11][offset:offset+4]
        want = int.from_bytes(data, "little" if order == "LittleEndian" else "big")
        read = f"word := wire.{order}.Uint32(view)"
        bad = f"println(42 / (int(word) - {want}))"
        body.extend(["outer := packet[1:11]", f"view := outer[{offset}:{offset+4}]",
                     read, f"packet[{offset+1}] = 99", "println(int(word))"])
        lines = [*HEADER.splitlines(), "func main() {", *body, bad, "}"]
        line, col = lines.index(bad) + 1, bad.index("(int") + 1
        origin = f"{path}:{lines.index(read)+1}:{read.index('wire')+1}"
        path.write_text("\n".join(lines))
        reject(path, line, col, "E107: integer division by zero",
               f"note: {origin}: binary.{order}.Uint32 returns {want}")
        name = f"case{len(calls)}"
        functions += [f"func {name}() {{", *body, f"println(42 / (int(word) - {want} + 1))", "}"]
        calls.append(f"{name}()")
        expected += [want, 42]
    source = "\n".join([*functions, "func main() {", *calls, "}"])
    execute(directory, source, expected, allocations=allocations)
    return len(calls), allocations


def write_words(directory):
    source = """
func store(packet &mut []byte, pos, value int) {
    outer := &mut packet[1:9]
    target := &mut outer[pos:pos+4]
    wire.BigEndian.PutUint32(target, uint32(value))
    for _, b := range packet { println(b) }
    wire.LittleEndian.PutUint32(&mut packet[1+pos:], uint32(value))
    for _, b := range packet { println(b) }
    println(int(wire.BigEndian.Uint32(packet[1+pos:])))
    println(int(wire.LittleEndian.Uint32(packet[1+pos:])))
}

func main() {
    packet := []byte{7,8,9,10,11,12,13,14,15,16}
    for i := 0; i < 256; i++ {
        store(&mut packet, i%5, i*16843009)
        for j := 1; j < 4294967296; j = j * 256 {
            store(&mut packet, i%5, i*j)
        }
    }
}
"""
    expected = []
    packet = bytearray(range(7, 17))
    for i in range(256):
        start = i % 5 + 1
        for value in (i * 16843009, i, i << 8, i << 16, i << 24):
            for order in ("big", "little"):
                packet[start:start+4] = value.to_bytes(4, order)
                expected.extend(packet)
            expected.append(int.from_bytes(packet[start:start+4], "big"))
            expected.append(value)
    execute(directory, source, expected)
    for order, size in product(ORDERS, range(4)):
        # The allocator prints the eight bytes at the trap. An early write
        # to the valid prefix would be visible even though the call failed.
        short = f"""func main() {{
    packet := []byte{{7,8,9,10,11,12,13,14}}
    view := &mut packet[2:2+external_bound({size})]
    println(len(view))
    wire.{order}.PutUint32(view, 16909060)
}}
"""
        execute(directory, short, [size, *range(7, 15)], trap=True, watch=8)
    return len(expected)


def append_words(directory):
    """Cross each capacity boundary while preserving the prefix and the first word."""
    source = """
func packet(size, room int, word uint32, little bool) {
    data := make([]byte, size, size + room)
    for i := 0; i < size; i++ { data[i] = 241 + i }
    if little {
        data = wire.LittleEndian.AppendUint32(data, word)
        data = wire.BigEndian.AppendUint32(data, word)
    } else {
        data = wire.BigEndian.AppendUint32(data, word)
        data = wire.LittleEndian.AppendUint32(data, word)
    }
    println(len(data))
    println(cap(data))
    for _, b := range data { println(b) }
    println(int(wire.LittleEndian.Uint32(data[size:])))
    println(int(wire.BigEndian.Uint32(data[size+4:])))
}
"""
    words = (0, 1, 255, 256, 0x01234567, 0x7fffffff, 0x80000000, 0xffffffff)
    expected, calls = [], []
    resized = 0
    for size, room, value, little in product(range(6), range(10), words, (False, True)):
        calls.append(f"packet({size}, {room}, {value}, {str(little).lower()})")
        first = value.to_bytes(4, "little" if little else "big")
        data = bytes(range(241, 241 + size)) + first + first[::-1]
        cap = size + room
        while cap < len(data):
            resized += int(cap > 0)
            cap = 2 * cap + 1
        expected.extend([len(data), cap, *data, int.from_bytes(first, "little"),
                         int.from_bytes(first[::-1], "big")])
    source += "func main() {\n" + "\n".join(calls) + "\n}\n"
    execute(directory, source, expected, allocations=len(calls), resizes=resized)
    return len(calls), len(expected), resized


def append_lifetimes(directory):
    source = """package main

import ("bytes"; wire "encoding/binary")

func packet(src &[]byte, mode int) []byte {
    part := bytes.Clone(src[1:3])
    if mode == 0 {
        return wire.LittleEndian.AppendUint32(part, 16909060)
    }
    if mode == 1 {
        return wire.BigEndian.AppendUint32(wire.LittleEndian.AppendUint32(part, 16909060), 4278321924)
    }
    if mode == 2 {
        wire.BigEndian.AppendUint32(part, 4294967295)
        return bytes.Clone(src[2:4])
    }
    part = wire.BigEndian.AppendUint32(part, 4278321924)
    return wire.LittleEndian.AppendUint32(part, 16909060)
}

func report(mode int) {
    src := []byte{7, 8, 9, 10}
    out := packet(src, mode)
    out[0] = 99
    println(len(out))
    for _, b := range out { println(b) }
    for _, b := range src { println(b) }
}

func main() {
    for i := 0; i < 4; i++ { report(i) }
}
"""
    expected = []
    little = (0x01020304).to_bytes(4, "little")
    big = (0xff020304).to_bytes(4, "big")
    for packet in (b"\x08\x09" + little, b"\x08\x09" + little + big,
                   b"\x09\x0a", b"\x08\x09" + big + little):
        expected.extend([len(packet), 99, *packet[1:], 7, 8, 9, 10])
    execute(directory, source, expected, allocations=9, resizes=8, header="")

    path = directory / "moved.gown"
    for order in ORDERS:
        for nested in (False, True):
            expr = f"wire.{order}.AppendUint32(out, 1)"
            if nested:
                expr = f"wire.{order}.AppendUint32({expr}, 2)"
            move = f"    next := {expr}"
            invalid = source.replace("    out[0] = 99", move + "\n    out[0] = 99")
            path.write_text(invalid)
            line = invalid.splitlines().index(move) + 1
            reject(path, line + 1, 5, "E204: use of moved buffer 'out'",
                   f"note: {path}:{line}:{move.index('out, 1')+1}: ownership of 'out' moves here")


def append_failures(directory):
    """The trap adapter reads exactly the initialized prefix at each failed growth."""
    path, ir, exe = [directory / name for name in ("grow.gown", "grow.ll", "grow")]
    for first, second in (ORDERS, ORDERS[::-1]):
        path.write_text(f"""package main
import wire "encoding/binary"
func main() {{
    var data []byte
    data = wire.{second}.AppendUint32(wire.{first}.AppendUint32(data, 16909060), 4278321924)
    println(len(data))
    for _, b := range data {{ println(b) }}
}}
""")
        little = first == "LittleEndian"
        packet = ((0x01020304).to_bytes(4, "little" if little else "big")
                  + (0xff020304).to_bytes(4, "big" if little else "little"))
        code = subprocess.check_output([CLI, "emit-llvm", path, "--allocator", "external"],
                                       text=True, timeout=20)
        ir.write_text(instrument(code))
        for opt in ("-O0", "-O2"):
            subprocess.run([CLANG, opt, "-Wno-override-module", "-DGOWN_TEST_TRAP_GROWTH",
                            ir, ROOT / "tests/memory.c", "-o", exe], check=True, timeout=30)
            for step in range(5):
                env = os.environ.copy()
                env.pop("GOWN_TEST_FAIL", None)
                env.pop("GOWN_TEST_FAIL_RESIZE_AT", None)
                if step == 0:
                    env["GOWN_TEST_FAIL"] = "1"
                elif step < 4:
                    env["GOWN_TEST_FAIL_RESIZE_AT"] = str(step)
                run = subprocess.run([exe], text=True, capture_output=True, timeout=10, env=env)
                success = step == 4
                before = [len(packet), *packet] if success else packet[:(1 << step) - 1]
                counts = (f"acquired={int(step > 0)} released={int(step > 0)} "
                          f"resized={max(0, step - 1)}")
                if (run.returncode != (0 if success else 77) or
                        run.stdout.splitlines() != [*map(str, before), counts]):
                    raise SystemExit(f"{opt} first={first}, growth {step}: expected "
                                     f"{before}, {counts}, got {run}")


def literal_stores(directory):
    header = HEADER.replace('import wire "encoding/binary"',
                            'import (wire "encoding/binary"; "bytes")')
    path = directory / "neighbors.gown"
    functions, calls, expected = [], [], []
    originals = (bytes(range(12)), bytes.fromhex("ff0081ff807fff00ff0080fe"))
    for raw, start, order in product(originals, range(7), ORDERS):
        literal = "[]byte{" + ",".join(map(str, raw)) + "}"
        name = f"probe{len(calls)}"
        body = [f"func {name}(value uint32) {{", f"packet := {literal}",
                "before := bytes.Clone(packet[1:11])", "outer := &mut packet[1:11]",
                f"wire.{order}.PutUint32(&mut outer[{start}:{start+4}], value)",
                "after := bytes.Clone(packet[1:11])", "total := 0", "var diff int"]
        # A zero sum of squares proves every unmodified byte stayed known.
        # Each difference fits in eight magnitude bits, so the sum cannot wrap.
        for base, first, data in (("before", 0, raw[1:11]), ("after", 0, raw[1:11]),
                                  ("packet", 1, raw)):
            for i, byte in enumerate(data):
                if base != "before" and start+first <= i < start+first+4:
                    continue
                body += [f"diff = {base}[{i}] - {byte}", "total = total + diff*diff"]
        bad = "println(1 / total)"
        lines = [*header.splitlines(), *body, bad, "}", "func main() {}"]
        path.write_text("\n".join(lines))
        reject(path, lines.index(bad)+1, bad.index("total")+1, "E107: integer division by zero")
        functions += [*body, "println(1 / (total+1))"]
        for i in range(start, start+4):
            functions.append(f"println(256 / (after[{i}] - {raw[i+1]}))")
        functions += [f"wire.{order}.PutUint32(&mut packet[{start+1}:], 0)",
                      "for _, b := range packet { println(b) }",
                      "for _, b := range before { println(b) }",
                      "for _, b := range after { println(b) }", "}"]
        for word in (0x11223344, 0xf1f2f3f4):
            calls.append(f"{name}(uint32(external_bound({word})))")
            patch = word.to_bytes(4, "little" if order == "LittleEndian" else "big")
            saved = bytearray(raw[1:11])
            saved[start:start+4] = patch
            expected.append(1)
            for i in range(start, start+4):
                delta = saved[i] - raw[i+1]
                expected.append((256 // abs(delta)) * (1 if delta > 0 else -1))
            packet = bytearray(raw)
            packet[start+1:start+5] = bytes(4)
            expected.extend(packet + raw[1:11] + saved)
    source = "\n".join([*functions, "func main() {", *calls, "}"])
    execute(directory, source, expected, allocations=3*len(calls), header=header)
    return len(calls), len(expected)


def joined_packets(directory):
    # Clone equal-sized views from different offsets. Every subset of the
    # six bytes can change on the second branch.
    header = HEADER.replace('import wire "encoding/binary"',
                            'import (wire "encoding/binary"; "bytes")')
    path = directory / "join.gown"
    functions, calls, expected = [], [], []
    left = bytes([1, 0, 127, 128, 254, 255])
    for mask in range(64):
        right = bytes(b ^ ((mask >> i) & 1) for i, b in enumerate(left))
        name = f"join{mask}"
        body = [f"func {name}(takeRight bool) {{",
                "lhs := []byte{91," + ",".join(map(str, left)) + ",92}",
                "rhs := []byte{33,34," + ",".join(map(str, right)) + ",35}",
                "var dst []byte",
                "if takeRight { dst = bytes.Clone(rhs[2:8]) } else { dst = bytes.Clone(lhs[1:7]) }",
                "lhs[1] = 255", "rhs[2] = 0", "total := 0", "var diff int"]
        for i, (a, b) in enumerate(zip(left, right)):
            if a == b:
                body += [f"diff = dst[{i}] - {a}", "total = total + diff*diff"]
            else:
                # Treating either branch as the sole possible value would
                # reject a valid calculation on the opposite branch.
                body += [f"if takeRight {{ println(42/(dst[{i}]-{a})) }} "
                         f"else {{ println(42/(dst[{i}]-{b})) }}"]
        if mask != 63:
            bad = "println(1 / total)"
            lines = [*header.splitlines(), *body, bad, "}", "func main() {}"]
            path.write_text("\n".join(lines))
            reject(path, lines.index(bad)+1, bad.index("total")+1, "E107: integer division by zero")
        functions += [*body, "println(1 / (total+1))", "for _, b := range dst { println(b) }",
                      "println(int(wire.LittleEndian.Uint32(dst[1:])))",
                      "println(int(wire.BigEndian.Uint32(dst[1:])))", "}"]
        for take, data, other in (("true", right, left), ("false", left, right)):
            calls.append(f"{name}({take})")
            expected.extend(42 // (v-w) for v, w in zip(data, other) if v != w)
            expected += [1, *data, int.from_bytes(data[1:5], "little"),
                         int.from_bytes(data[1:5], "big")]
    execute(directory, "\n".join([*functions, "func main() {", *calls, "}"]), expected,
            allocations=3*len(calls), header=header)
    return len(calls), len(expected)


def mixed_joins(directory):
    header = HEADER.replace('import wire "encoding/binary"',
                            'import (wire "encoding/binary"; "bytes")')
    path = directory / "mixed.gown"
    functions, calls, expected = [], [], []
    raw = bytes([1, 2, 127, 128, 254, 255])
    for hole, start, flip in product(range(6), range(3), (False, True)):
        other = 3 - start
        changed = (hole+1) % 6
        name = f"mixed{len(calls)}"
        left = bytes([77])*start + raw + bytes([88])
        body = [f"func {name}(takeFirst bool, value int) {{",
                "lhs := []byte{" + ",".join(map(str, left)) + "}",
                "rhs := make([]byte, 10)"]
        body.extend(f"rhs[{other+i}] = {v}" for i, v in enumerate(raw) if i != changed)
        body += [f"rhs[{other+hole}] = value", "var dst []byte"]
        a = f"bytes.Clone(lhs[{start}:{start+6}])"
        b = f"bytes.Clone(rhs[{other}:{other+6}])"
        if flip:
            a, b = b, a
        body += [f"if takeFirst {{ dst = {a} }} else {{ dst = {b} }}",
                 f"lhs[{start+hole}] = 71", f"rhs[{other+hole}] = 72",
                 "total := 0", "var diff int"]
        for i, v in enumerate(raw):
            if i != hole and i != changed:
                body += [f"diff = dst[{i}] - {v}", "total = total + diff*diff"]
        bad = "println(1 / total)"
        lines = [*header.splitlines(), *body, bad, "}", "func main() {}"]
        path.write_text("\n".join(lines))
        reject(path, lines.index(bad)+1, bad.index("total")+1, "E107: integer division by zero")
        take_sparse = "takeFirst" if flip else "!takeFirst"
        functions += [*body, "println(1 / (total+1))",
                      f"if {take_sparse} {{ println(512/(dst[{hole}]-{raw[hole]})) }}",
                      "for _, b := range dst { println(b) }",
                      "println(int(wire.LittleEndian.Uint32(dst[1:])))", "}"]
        for value in (None, 17, 93):
            sparse = value is not None
            first = "true" if sparse == flip else "false"
            calls.append(f"{name}({first}, external_bound({value or 0}))")
            result = bytearray(raw)
            expected.append(1)
            if sparse:
                result[hole] = value
                result[changed] = 0
                delta = value - raw[hole]
                expected.append((512 // abs(delta)) * (1 if delta > 0 else -1))
            expected.extend(result)
            expected.append(int.from_bytes(result[1:5], "little"))
    execute(directory, "\n".join([*functions, "func main() {", *calls, "}"]), expected,
            allocations=3*len(calls), header=header)
    return len(calls), len(expected)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="gown words ") as tmp:
        root = Path(tmp)
        count = values(root)
        short_inputs(root)
        print(f"byte order O0/O2: {count} windows, {2*count} words, one release, "
              "4 guarded skips, 8 traps and 8 matching E104 diagnostics with controls")
        checks, allocated = known_words(root)
        print(f"known words O0/O2: {checks} E107 diagnostics and controls, "
              f"{2*checks} results, {allocated} releases")
        results = write_words(root)
        print(f"word stores O0/O2: 2560 writes, {results} results, 8 traps before mutation")
        calls, results, resizes = append_words(root)
        print(f"word appends O0/O2: {2*calls} appends, {results} results, {resizes} resizes and {calls} releases")
        append_lifetimes(root)
        append_failures(root)
        print("word cleanup O0/O2: 4 exit paths, 9 releases, 4 rejected moves, 8 growth traps and 2 controls")
        calls, results = literal_stores(root)
        print(f"literal word stores O0/O2: {calls//2} matching diagnostics, "
              f"{calls} controls, {results} results and {3*calls} releases")
        calls, results = joined_packets(root)
        print(f"joined packets O0/O2: 63 matching diagnostics, {calls} branches, "
              f"{results} results and {3*calls} releases")
        calls, results = mixed_joins(root)
        print(f"mixed joins O0/O2: {calls//3} matching diagnostics, {calls} branches, "
              f"{results} results and {3*calls} releases")
