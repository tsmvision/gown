"""Compare literal-key maps with an independent dictionary model."""
from itertools import product
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
KEYS = ("", 'a"b', "日")
VALUES = (None, -(2**63), 0, 7, 2**63 - 1)
ROWS = [{k: v for k, v in zip(KEYS, row) if v is not None}
        for row in product(VALUES, repeat=len(KEYS))]


def make_map(reverse):
    """Build a row from its base-five digits in either insertion order."""
    name = "right" if reverse else "left"
    body = [f"func {name}(i int) map[string]int {{", "    var m map[string]int"]
    for index in sorted(range(len(KEYS)), reverse=reverse):
        key = json.dumps(KEYS[index], ensure_ascii=False)
        step = len(VALUES) ** (len(KEYS) - index - 1)
        for digit, value in enumerate(VALUES[1:], 1):
            text = "-9223372036854775807 - 1" if value == -(2**63) else str(value)
            body.append(f"    if i / {step} % {len(VALUES)} == {digit} {{ m[{key}] = {text} }}")
    return "\n".join([*body, "    return m", "}\n"])


def program():
    lookups = "\n".join(
        f'            if v, ok := b[{json.dumps(k, ensure_ascii=False)}]; ok {{ println(v) }} else {{ println("absent") }}'
        for k in KEYS
    )
    return f"""package main
import ("maps"; "cmp")
{make_map(False)}
{make_map(True)}
func main() {{
    for i := 0; i < {len(ROWS)}; i++ {{
        a := left(i)
        saved := maps.Clone(a)
        for j := 0; j < {len(ROWS)}; j++ {{
            b := right(j)
            if maps.Equal(a, b) {{ println(1) }} else {{ println(0) }}
            if maps.EqualFunc(a, b, cmp.Less) {{ println(1) }} else {{ println(0) }}
            if maps.EqualFunc(a, b, func(x, y int) bool {{
                return (x < 0) == (y < 0)
            }}) {{ println(1) }} else {{ println(0) }}
            maps.Copy(&mut b, a)
            println(len(b))
{lookups}
        }}
        if !maps.Equal(saved, a) {{ println(-1) }}
    }}
}}
"""


def main():
    pairs = list(product(ROWS, repeat=2))
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="maps-") as tmp:
        src, module, exe = (Path(tmp) / name for name in ("maps.gown", "maps.ll", "maps"))
        src.write_text(program(), encoding="utf-8")
        subprocess.run([CLI, "check", src], check=True, timeout=15)
        module.write_bytes(subprocess.check_output([CLI, "emit-llvm", src], timeout=15))
        for level in ("-O0", "-O2"):
            subprocess.run([CLANG, level, "-Wno-override-module", module, "-o", exe],
                           check=True, timeout=30)
            actual = subprocess.check_output([exe], text=True, timeout=10).splitlines()
            width = 4 + len(KEYS)
            if len(actual) != len(pairs) * width:
                raise SystemExit(f"{level} expected {len(pairs) * width} values, got {len(actual)}")
            for i, (a, b) in enumerate(pairs):
                merged = dict(b)
                merged.update(a)
                same = a.keys() == b.keys()
                less = same and all(a[k] < b[k] for k in a)
                sign = same and all((a[k] < 0) == (b[k] < 0) for k in a)
                expected = [str(int(x)) for x in (a == b, less, sign, len(merged))]
                expected.extend(str(merged.get(key, "absent")) for key in KEYS)
                observed = actual[i * width:(i + 1) * width]
                if observed != expected:
                    raise SystemExit(f"{level} {a}, {b} expected {expected}, got {observed}")
    print(f"maps O0/O2: {len(pairs)} comparisons and merges, {2 * len(pairs)} predicate results, {len(ROWS)} snapshots")


if __name__ == "__main__":
    main()
