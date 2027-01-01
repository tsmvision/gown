"""Port the pinned Go Unicode data and compare every resulting row offline."""

import re

CATEGORIES = {
    "L": "LETTER", "Nd": "DIGIT", "Ll": "LOWER", "Lt": "TITLE", "Lu": "UPPER",
    "M": "MARK", "N": "NUMBER", "P": "PUNCT", "S": "SYMBOL", "Zs": "SPACING",
}


def ranges(source, symbol):
    body = source.split(f"var _{symbol} = &RangeTable{{")[1].split("\n}")[0]
    rows = re.findall(r"\{(0x[\da-f]+), (0x[\da-f]+), (\d+)\},", body)
    if not rows or len(rows) != body.count("{0x"):
        raise ValueError(f"unrecognized range in {symbol}")
    end = -1
    for a, b, s in rows:
        lo, hi, stride = int(a, 16), int(b, 16), int(s)
        if not (end < lo <= hi <= 0x10ffff and stride > 0 and (hi - lo) % stride == 0):
            raise ValueError(f"bad {symbol} row {a}, {b}, {s}")
        end = hi
    return rows


def rows_of(source, marker, pattern):
    body = source.split(marker)[1].split("\n}")[0]
    rows = re.findall(pattern, body)
    if not rows or len(rows) != len(body.strip().splitlines()):
        raise ValueError(f"unexpected table after {marker}")
    return rows


def sync(root, source, write=False):
    if 'const Version = "17.0.0"' not in source:
        raise ValueError("expected Unicode 17.0.0")
    # Decode the independent Latin-1 masks used by the Go fast path.
    bits = {"pC": 1, "pP": 2, "pN": 4, "pS": 8, "pZ": 16, "pLu": 32,
            "pLl": 64, "pLo": 96, "pp": 128, "0": 0}
    properties = rows_of(source, "var properties = [MaxLatin1 + 1]uint8{", r"(0x\w+): ([^,\n]+),")
    expected = {}
    for code, fields in properties:
        mask = 0
        for key in fields.split(" | "):
            mask |= bits[key]
        expected[int(code, 16)] = mask
    program = (root / "tests/pass/go-unicode.gown").read_text(encoding="utf-8")
    actual = [(c, int(b)) for a, z, b in re.findall(r"latin\((\d+), (\d+), (\d+)\)", program)
              for c in range(int(a), int(z) + 1)]
    if len(expected) != 256 or actual != sorted(expected.items()):
        raise ValueError("Latin-1 property fixture differs from Go")
    refs = root / "compiler/gownc/src"
    rust = refs / "unicode.rs"
    llvm = refs / "llvm/unicode.ll"
    gown = root / "library/unicode/letter.gown"
    space = {r for a, b, s in ranges(source, "White_Space")
             for r in range(int(a, 16), int(b, 16) + 1, int(s))}
    if space != {*range(9, 14), 32, 133, 160, 5760, *range(8192, 8203), 8232, 8233, 8239, 8287, 12288}:
        raise ValueError("review the compiler and library white-space rules")

    header = rust.read_text(encoding="utf-8").split("// _L,")[0]
    blocks = []
    for symbol, name in CATEGORIES.items():
        rows = ranges(source, symbol)
        public = "pub(crate) " if symbol in ("L", "Nd") else ""
        entries = "".join(f"    ({a}, {b}, {s}),\n" for a, b, s in rows)
        blocks.append(f"// _{symbol}, with the 16-bit and 32-bit ranges in source order.\n"
                      f"{public}const {name}: Ranges = &[\n{entries}];\n")

    cases = rows_of(source, "var _CaseRanges = []CaseRange{", r"\{(0x\w+), (0x\w+), d\{([^}]+)\}\},")
    entries = []
    for lo, hi, delta in cases:
        changes = [1114112 if d == "UpperLower" else int(d) for d in delta.split(", ")]
        if len(changes) != 3:
            raise ValueError("expected three case deltas")
        row = (int(lo, 16), int(hi, 16), *changes)
        entries.append("  [5 x i32] [" + ", ".join(f"i32 {i}" for i in row) + "]")
    ir = llvm.read_text(encoding="utf-8")
    count = len(cases)
    ir = (ir.split("@.unicode.cases =")[0] + f"@.unicode.cases = private constant [{count} x [5 x i32]] [\n"
          + ",\n".join(entries) + "\n]\n\ndefine " + ir.split("\n\ndefine ")[1])
    ir = re.sub(r"icmp ult i64 %row, \d+", f"icmp ult i64 %row, {count}", ir)
    ir = re.sub(r"getelementptr \[\d+ x", f"getelementptr [{count} x", ir)

    orbit = rows_of(source, "var caseOrbit = []foldPair{", r"\{(0x\w+), (0x\w+)\},")
    text = gown.read_text(encoding="utf-8")
    text = re.sub(r"const caseRangeCount = \d+", f"const caseRangeCount = {count}", text)
    start = text.index("\n", text.index("switch r {", text.index("func SimpleFold(")))
    end = text.index("\n\t}", start)
    fold = "".join(f"\n\tcase {int(a, 16)}:\n\t\treturn {int(b, 16)}" for a, b in orbit)
    for path, expected in [(rust, header + "\n".join(blocks)), (llvm, ir), (gown, text[:start] + fold + text[end:])]:
        if path.read_text(encoding="utf-8") != expected:
            if not write:
                raise ValueError(f"{path} differs from the pinned Go tables")
            path.write_text(expected, encoding="utf-8")
    print(f"Unicode 17.0.0, {len(blocks)} categories, {count} case ranges, {len(orbit)} special folds")
