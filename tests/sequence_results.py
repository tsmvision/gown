"""Compare static diagnostics and dynamic results on the same overlapping views."""
from itertools import combinations_with_replacement, product
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
FUNCTIONS = ("Index", "LastIndex", "Count", "Compare")
INPUTS = ("λxλ", "한한한", "a猫😀", "aaaa", b"\0\xff\0", b"aaaa",
          b"\xc2\x80\xff", b"\xe0\xa0\xc2\x80", b"\xf0\x90\x80A")


def cases(item):
    if isinstance(item, str):
        package = "strings"
        literal = json.dumps(item, ensure_ascii=False)
        data = item.encode()
        ends = [len(item[:i].encode()) for i in range(len(item) + 1)]
    else:
        package = "bytes"
        literal = "[]byte{" + ",".join(map(str, item)) + "}"
        data = item
        ends = range(len(data) + 1)
    intervals = list(combinations_with_replacement(ends, 2))
    rows = []
    for (a, b), (c, d) in product(intervals, repeat=2):
        s, p = data[a:b], data[c:d]
        # Surrogateescape counts each malformed byte separately.
        count = s.count(p) if p else 1 + len(s.decode("utf-8", errors="surrogateescape"))
        rows.append(((a, b, c, d), (s.find(p), s.rfind(p), count, (s > p) - (s < p))))
    return package, literal, rows


def static_checks(path, package, literal, rows):
    # Each difference is small. A zero sum of squares requires all
    # operations on every pair to have a known, correct result.
    source = ["package main", f'import seq "{package}"', "func main() {",
              f"x := {literal}", "var diff int", "var total int"]
    first = len(source)
    for expr, want in rows:
        source.append(f"diff = {expr} - ({want})")
        source.append("total = total + diff*diff")
    line = len(source) + 1
    source.extend(["println(1 / total)", "}"])
    path.write_text("\n".join(source), encoding="utf-8")
    reject(path, literal, line, 13)
    # Perturb one term. The same program must now pass validation.
    source[first] += " + 1"
    path.write_text("\n".join(source), encoding="utf-8")
    subprocess.run([CLI, "check", path], check=True, timeout=30)


def reject(path, case, line, column):
    errors = []
    for action in ("check", "emit-llvm"):
        result = subprocess.run([CLI, action, path], text=True, capture_output=True, timeout=30)
        expected = f"{path}:{line}:{column}: E107:"
        if result.returncode != 1 or result.stdout or not result.stderr.startswith(expected):
            raise SystemExit(f"{case} {action} expected {expected}\n{result.stderr}")
        errors.append(result.stderr)
    assert errors[0] == errors[1], (case, errors)


def run_native(path, ir, exe, answers):
    ir.write_bytes(subprocess.check_output([CLI, "emit-llvm", path], timeout=45))
    for level in ("-O0", "-O2"):
        subprocess.run([CLANG, level, "-Wno-override-module", ir, "-o", exe],
                       check=True, timeout=60)
        values = list(map(int, subprocess.check_output([exe], timeout=15).splitlines()))
        assert len(values) == len(answers), (level, len(values), len(answers))
        for actual, case in zip(values, answers):
            assert actual == case[-1], (level, case, actual)


def sparse_searches(path, ir, exe):
    """Compare each edited window with an independently saved subrange."""
    header = ["package main", 'import b "bytes"']
    needles = (0, 17, 255)

    def setup(values, lo, hi):
        lines = ["data := make([]byte, 6)", "data[0] = 255", "data[5] = 255"]
        lines.extend(f"data[{i}] = {v}" for i, v in enumerate(values, 1) if v)
        return [*lines, "mid := &mut data[1:5]", f"saved := b.Clone(mid[{lo}:{hi}])",
                "mid[2] = 17", f"now := mid[{lo}:{hi}]",
                "keys := make([]byte, 5)", "keys[0] = 91", "keys[4] = 93",
                "keys[2] = 17", "keys[3] = 255", "patterns := keys[1:4]"]

    expressions = []
    for name in ("saved", "now"):
        for index, value in enumerate(needles):
            part = f"patterns[{index}:{index + 1}]"
            expressions.extend([f"b.IndexByte({name}, {value})", f"b.LastIndexByte({name}, {value})",
                                f"b.Index({name}, {part})", f"b.LastIndex({name}, {part})",
                                f"b.Count({name}, {part})"])
    functions = [*header, "func probe(p,q,r,s,lo,hi int) {", *setup(("p", "q", "r", "s"), "lo", "hi"),
                 *(f"println({expr})" for expr in expressions), "}", "func main() {"]
    answers = []
    intervals = list(combinations_with_replacement(range(5), 2))
    for values, (lo, hi) in product(product((0, 255), repeat=4), intervals):
        data = bytearray(values)
        saved = data[lo:hi]
        data[2] = 17
        expected = []
        for window in (saved, data[lo:hi]):
            for value in needles:
                part = bytes([value])
                expected.extend([window.find(value), window.rfind(value), window.find(part),
                                 window.rfind(part), window.count(part)])
        call = "probe(" + ",".join(map(str, (*values, lo, hi))) + ")"
        functions.append(call)
        lines = [*header, "func main() {", *setup(values, lo, hi), "var diff int", "var total int"]
        for expr, want in zip(expressions, expected, strict=True):
            answers.append((call, expr, want))
            lines.extend([f"diff = {expr} - ({want})", "total = total + diff*diff"])
        lines.extend(["println(1 / total)", "}"])
        path.write_text("\n".join(lines))
        reject(path, call, len(lines) - 1, 13)
        lines[-2] = "println(1 / (total + 1))"
        path.write_text("\n".join(lines))
        subprocess.run([CLI, "check", path], check=True, timeout=15)
    path.write_text("\n".join([*functions, "}"]))
    run_native(path, ir, exe, answers)
    print(f"sparse searches O0/O2: {len(answers) // len(expressions)} matching diagnostics "
          f"and controls, {len(answers)} results")


def partial_searches(path, ir, exe):
    """Prove only positions that no dynamic byte can precede in search order."""
    raw = bytes([0, 255, 17, 0, 255, 17])
    needles = (0, 17, 255)
    patterns = ((0, 2), (1, 3), (0, 3), (2, 4))
    header = ["package main", 'import b "bytes"']
    functions, calls, answers = [*header], [], []
    rejected = 0
    multi = 0
    for mask in range(1, 63):
        holes = [i for i in range(len(raw)) if mask & (1 << i)]
        name = f"partial{mask}"
        body = [f"func {name}(v int) {{", "x := []byte{17,0,255,17,0,255,17,0}",
                "outer := &mut x[1:7]"]
        body.extend(f"outer[{i}] = v" for i in holes)
        body += ["snapshot := b.Clone(x)", "x[2] = 93", "inner := snapshot[1:]",
                 "view := inner[:6]", "keys := []byte{31,0,17,255,32}"]
        checks, expressions = [], []
        for j, needle in enumerate(needles, 1):
            for reverse in (False, True):
                method = "LastIndex" if reverse else "Index"
                pos = raw.rfind(needle) if reverse else raw.find(needle)
                known = pos > holes[-1] if reverse else pos < holes[0]
                for expr in (f"b.{method}Byte(view,{needle})",
                             f"b.{method}(view,keys[{j}:{j+1}])"):
                    expressions.append((expr, needle, reverse))
                    if known:
                        checks.extend([f"diff = {expr} - {pos}", "total = total + diff*diff"])
        # A full match must fit strictly before the first unknown in
        # search order. A match straddling the boundary proves nothing.
        body.append("words := []byte{88,0,255,17,0,51}")
        for lo, hi in patterns:
            part = raw[lo:hi]
            for reverse in (False, True):
                method = "LastIndex" if reverse else "Index"
                pos = raw.rfind(part) if reverse else raw.find(part)
                expr = f"b.{method}(view,words[{lo+1}:{hi+1}])"
                expressions.append((expr, part, reverse))
                known = pos > holes[-1] if reverse else pos + len(part) <= holes[0]
                if known:
                    multi += 1
                    checks.extend([f"diff = {expr} - {pos}", "total = total + diff*diff"])
        if checks:
            lines = [*header, "func main() {}", *body, "var total int", "var diff int",
                     *checks, "println(1 / total)", "}"]
            path.write_text("\n".join(lines))
            reject(path, name, len(lines)-1, 13)
            lines[-2] = "println(1 / (total + 1))"
            path.write_text("\n".join(lines))
            subprocess.run([CLI, "check", path], check=True, timeout=15)
            rejected += 1
        functions.extend([*body, *(f"println({expr})" for expr, _, _ in expressions), "}"])
        for value in (*needles, 93):
            current = bytearray(raw)
            for i in holes:
                current[i] = value
            call = f"{name}({value})"
            calls.append(call)
            for expr, needle, reverse in expressions:
                pos = current.rfind(needle) if reverse else current.find(needle)
                answers.append((call, expr, pos))
    path.write_text("\n".join([*functions, "func main() {", *calls, "}"]))
    run_native(path, ir, exe, answers)
    print(f"partial searches O0/O2: {rejected} matching diagnostics and controls, "
          f"{multi} known multi-byte matches, {len(calls)} calls, {len(answers)} results")


def partial_comparisons(path, ir, exe):
    """Compare views with a dynamic byte before or after a known difference."""
    header = ["package main", 'import b "bytes"']
    raw = bytes([0, 128, 127, 254, 17, 0])
    functions, calls, answers = [*header], [], []
    rejected = 0
    for first, second, diff, hole in product(("raw", "sparse"), ("raw", "sparse"),
                                             range(4), range(4)):
        if diff == hole:
            continue
        a = bytearray(raw)
        b = bytearray(raw)
        b[1+diff] ^= 1
        name = f"compare{len(calls)}"
        lines = [f"func {name}(v int) {{"]
        for kind, var, contents in ((first, "a", a), (second, "b2", b)):
            if kind == "raw":
                lines.append(f"{var} := []byte{{" + ",".join(map(str, contents)) + "}")
            else:
                lines.append(f"{var} := make([]byte, 6)")
                lines.extend(f"{var}[{i}] = {n}" for i, n in enumerate(contents) if n)
        lines += [f"a[{1+hole}] = v", "left := a[1:]", "right := b2[:5]",
                  "av := left[:4]", "bv := right[1:]", "forward := b.Compare(av,bv)",
                  "reverse := b.Compare(bv,av)"]
        sign = int(a > b) - int(a < b)
        if diff < hole:
            for var, want in (("forward", sign), ("reverse", -sign)):
                bad = f"println(42 / ({var} - ({want})))"
                check = [*header, "func main() {}", *lines, bad, "}"]
                path.write_text("\n".join(check))
                reject(path, name, check.index(bad)+1, bad.index("("+var)+1)
                check[-2] = f"println(42 / ({var} - ({want}) + 1))"
                path.write_text("\n".join(check))
                subprocess.run([CLI, "check", path], check=True, timeout=15)
                rejected += 1
        else:
            # On the guarded path the earlier byte reverses the comparison.
            # Treating the old value as constant would reject the division.
            op = "<" if sign > 0 else ">"
            lines += [f"if v {op} {a[1+hole]} {{ println(42 / (forward - ({sign}))) }} "
                      "else { println(forward) }"]
        functions += [*lines, "println(forward)", "println(reverse)", "}"]
        for value in (0, raw[1+hole], 255):
            left = bytearray(a)
            left[1+hole] = value
            order = int(left > b) - int(left < b)
            call = f"{name}({value})"
            calls.append(call)
            if hole < diff:
                extra = order if order == sign else 42 // (order - sign)
                answers.append((call, "dynamic prefix", extra))
            answers += [(call, "forward", order), (call, "reverse", -order)]
    path.write_text("\n".join([*functions, "func main() {", *calls, "}"]))
    run_native(path, ir, exe, answers)
    print(f"partial comparisons O0/O2: {rejected} matching diagnostics and controls, "
          f"{len(calls)} calls, {len(answers)} results")


def edited_bytes(path, ir, exe):
    header = ["package main", 'import b "bytes"']
    values = (0, 32, 128, 160, 194, 255)

    def setup(index, replacement, last):
        return ["var empty []byte", "data := []byte{32,194,160,32}", "saved := b.Clone(data)",
                "view := &mut data[1:]", f"view[{index}] = {replacement}",
                f"piece := append(b.Clone(data[1:3]), {last})"]

    def expressions(name, last):
        return (f"b.IndexByte({name}, {last})", f"b.LastIndexByte({name}, {last})",
                f"len(b.TrimSpace({name}))", f"b.Count({name}, empty)")

    names = ("saved", "data", "piece")
    functions = [*header, "func probe(index, replacement, last int) {", *setup("index", "replacement", "last")]
    for name in names:
        functions.extend(f"println({expr})" for expr in expressions(name, "last"))
    functions += ["}", "func main() {"]
    answers = []
    cases = 0
    for index, value, last in product(range(3), values, values):
        before = bytes([32, 194, 160, 32])
        current = bytearray(before)
        current[index + 1] = value
        piece = current[1:3] + bytes([last])
        call = f"probe({index}, {value}, {last})"
        functions.append(call)
        cases += 1
        lines = [*header, "func main() {", *setup(index, value, last), "var total int", "var diff int"]
        for name, data in zip(names, (before, current, piece)):
            # Preserve malformed UTF-8 as individual non-space bytes.
            text = data.decode("utf-8", errors="surrogateescape")
            trimmed = text.strip().encode("utf-8", errors="surrogateescape")
            wanted = (data.find(last), data.rfind(last), len(trimmed), len(text) + 1)
            for expr, want in zip(expressions(name, last), wanted):
                answers.append((call, expr, want))
                lines.extend([f"diff = {expr} - ({want})", "total = total + diff*diff"])
        lines.append("println(1 / total)")
        path.write_text("\n".join([*lines, "}"]))
        reject(path, call, len(lines), 13)
        lines[-1] = "println(1 / (total + 1))"
        path.write_text("\n".join([*lines, "}"]))
        subprocess.run([CLI, "check", path], check=True, timeout=15)
    path.write_text("\n".join([*functions, "}"]))
    run_native(path, ir, exe, answers)
    print(f"edited bytes O0/O2: {cases} matching diagnostics and controls, {len(answers)} results")


def nested_checks(path, ir, exe):
    # Choose the outer and inner endpoints in absolute units first.
    # Convert only the child endpoints to offsets within the outer view.
    functions = ['package main', 'import ("strings"; "bytes")']
    calls, answers = ["func main() {"], []
    rejected = 0
    for pkg, typ, data in (("strings", "string", "λΩπδοβ"),
                           ("bytes", "[]byte", bytes([255, 128, 0, 19, 33, 250]))):
        var = f"input{pkg}"
        if isinstance(data, str):
            literal = json.dumps("!" + data, ensure_ascii=False)
            ends = [len(data[:i].encode()) for i in range(len(data) + 1)]
            raw = data.encode()
        else:
            literal = "[]byte{33," + ",".join(map(str, data)) + "}"
            ends = range(len(data) + 1)
            raw = data
        calls.append(f"{var} := {literal}")
        for left, start, end, right in combinations_with_replacement(ends, 4):
            if start == end:
                continue
            body = ["base := x[skip:]", f"outer := base[{left}:{right}]",
                    f"child := outer[{start-left}:{end-left}]"]
            signature = f"(x &{typ}, skip int) int {{"
            compare = f"return 12 / {pkg}.Compare(child, base[{start}:{end}])"
            source = ["package main", f'import "{pkg}"', "func probe" + signature,
                      *body, compare, "}", "func main() {}"]
            path.write_text("\n".join(source), encoding="utf-8")
            reject(path, source, source.index(compare) + 1, compare.index(pkg) + 1)
            rejected += 1
            a = raw[start:end]
            for delta in (-ends[1], ends[1]):
                lo, hi = start + delta, end + delta
                if lo not in ends or hi not in ends:
                    continue
                b = raw[lo:hi]
                assert a != b and len(a) == len(b)
                name = f"shift{len(answers)}"
                functions.extend([f"func {name}" + signature, *body,
                                  f"return 12 / {pkg}.Compare(child, base[{lo}:{hi}])", "}"])
                calls.append(f"println({name}({var},1))")
                answers.append((name, a, b, 12 if a > b else -12))
    path.write_text("\n".join(functions + calls + ["}"]), encoding="utf-8")
    run_native(path, ir, exe, answers)
    print(f"nested searches O0/O2: {rejected} matching rejections, {len(answers)} shifted views")


def integer_checks(path, ir, exe):
    # Derive each view directly from the host tuple. Dynamic indices on the
    # native path keep every operation independent of the compile-time proof.
    header = ['package main', 'import seq "slices"']
    functions = [
        "func order(x &[]int, a,b,c,d int) { println(seq.Compare(x[a:b],x[c:d])) }",
        "func find(x &[]int, a,b,v int) { println(seq.Index(x[a:b],v)) }",
        "func ends(x &[]int, a,b int) { println(seq.Min(x[a:b])); println(seq.Max(x[a:b])) }",
    ]
    calls, answers = ["func main() {"], []
    batches = 0
    targets = (-3, -1, 0, 2, 7)
    intervals = list(combinations_with_replacement(range(5), 2))
    samples = [(0, 0, 0, 0), (-1, 2, 0, -1), (7, 7, -3, -3),
               (-3, 0, 0, 2), (2, -1, 2, -1), (0, 7, 0, 7)]
    for i, values in enumerate(samples):
        rows = []
        literal = "[]int{" + ",".join(map(str, values)) + "}"
        calls.append(f"x{i} := {literal}")
        for a, b in intervals:
            left = values[a:b]
            view = f"x[{a}:{b}]"
            for target in targets:
                want = left.index(target) if target in left else -1
                rows.append((f"seq.Index({view},{target})", want))
                calls.append(f"find(x{i},{a},{b},{target})")
            if left:
                rows.extend([(f"seq.Min({view})", min(left)), (f"seq.Max({view})", max(left))])
                calls.append(f"ends(x{i},{a},{b})")
            for c, d in intervals:
                right = values[c:d]
                rows.append((f"seq.Compare({view},x[{c}:{d}])", (left > right) - (left < right)))
                calls.append(f"order(x{i},{a},{b},{c},{d})")
        answers.extend((values, expr, want) for expr, want in rows)
        for j in range(0, len(rows), 40):
            static_checks(path, "slices", literal, rows[j:j + 40])
            batches += 1
    path.write_text("\n".join(header + functions + calls + ["}"]), encoding="utf-8")
    run_native(path, ir, exe, answers)
    print(f"integer sequences O0/O2: {len(answers)} results, {batches} matching rejections and controls")


def permutation_checks(path, ir, exe, operation, sample, reorder):
    header = ["package main", 'import seq "slices"']
    functions, calls, answers = [], ["func main() {"], []
    moved = 0
    for zero in range(len(sample)):
        values = list(sample)
        values[zero] = 0
        literals = ["-9223372036854775807 - 1" if n == -(2**63) else str(n) for n in values]
        setup = ["x := []int{" + ",".join(literals) + "}", "saved := seq.Clone(x)"]
        mutate = f"seq.{operation}(inner)"
        functions.extend([f"func probe{zero}(a,b,c,d int) {{", *setup,
                          "outer := &mut x[a:d]", "inner := &mut outer[b:c]", mutate])
        for view in ("inner", "outer", "x", "saved"):
            functions.append(f"for i := 0; i < len({view}); i++ {{ println({view}[i]) }}")
        functions.append("}")
        for a, b, c, d in combinations_with_replacement(range(len(values) + 1), 4):
            # Compute the expected owner in absolute positions. Only Gown
            # receives the child interval relative to its parent.
            result = values.copy()
            result[b:c] = reorder(result[b:c])
            new = result.index(0)
            call = f"probe{zero}({a},{b-a},{c-a},{d})"
            calls.append(call)
            answers.extend((call, n) for n in result[b:c] + result[a:d] + result + values)
            lines = [*header, "func main() {", *setup, f"outer := &mut x[{a}:{d}]",
                     f"inner := &mut outer[{b-a}:{c-a}]", mutate]
            if new != zero:
                lines.append(f"println(1 / x[{zero}])")
                moved += 1
            lines.append(f"println(1 / x[{new}])")
            path.write_text("\n".join([*lines, "}"]))
            reject(path, call, len(lines), 13)
            lines[-1] = f"println(1 / x[{(new + 1) % len(values)}])"
            path.write_text("\n".join([*lines, "}"]))
            subprocess.run([CLI, "check", path], check=True, timeout=15)
    path.write_text("\n".join(header + functions + calls + ["}"]))
    run_native(path, ir, exe, answers)
    print(f"{operation} O0/O2: {len(calls) - 1} windows, {moved} relocated zeros, "
          f"{len(answers)} results and matching diagnostics")


def verify_positions(path, literal, rows):
    lines = ['package main', 'import seq "slices"', "func main() {",
             f"x := {literal}", "var total int", "var diff int"]
    for i, (a, b, target, pos) in enumerate(rows):
        lines.append(f"p{i}, _ := seq.BinarySearch(x[{a}:{b}], {target})")
        lines.extend([f"diff = p{i} - {pos}", "total = total + diff*diff"])
    line = len(lines) + 1
    lines.extend(["println(1 / total)", "}"])
    path.write_text("\n".join(lines), encoding="utf-8")
    reject(path, literal, line, 13)
    # Make the final difference nonzero.
    lines[line - 3] += " + 1"
    path.write_text("\n".join(lines), encoding="utf-8")
    subprocess.run([CLI, "check", path], check=True, timeout=20)


def verify_end(path, literal):
    # Every sample is below 4. A saved position is valid after extending the clone.
    lines = ['package main', 'import seq "slices"', "func main() {", f"x := {literal}",
             "a := seq.Clone(x[1:3])", "pos, _ := seq.BinarySearch(a, 4)", "println(a[pos])", "}"]
    path.write_text("\n".join(lines), encoding="utf-8")
    errors = []
    output = path.with_suffix(".out")
    env = dict(os.environ, GOWN_CLANG=str(path.with_suffix(".missing")))
    for action in ("check", "emit-llvm", "build", "run"):
        flags = ["-o", output] if action == "build" else []
        result = subprocess.run([CLI, action, path, *flags], text=True, capture_output=True,
                                timeout=20, env=env)
        assert not output.exists()
        assert result.returncode == 1 and not result.stdout, (literal, result)
        assert result.stderr.startswith(f"{path}:7:9: E104:"), (literal, result.stderr)
        assert f"{path}:6:11: slices.BinarySearch returns 2" in result.stderr, result.stderr
        errors.append(result.stderr)
    assert len(set(errors)) == 1, errors
    lines.insert(-2, "a = append(a, 4)")
    path.write_text("\n".join(lines), encoding="utf-8")
    subprocess.run([CLI, "check", path], check=True, timeout=20)


def insertion_checks(path, ir, exe):
    lines = ['package main', 'import seq "slices"', "func probe(x &[]int, a,b,v int) {",
             "pos, found := seq.BinarySearch(x[a:b], v)", "println(pos)",
             "if found { println(1) } else { println(0) }", "}", "func main() {"]
    answers = []
    searches = 0
    samples = list(combinations_with_replacement((-2, 0, 2), 4))
    for i, values in enumerate(samples):
        literal = "[]int{" + ",".join(map(str, values)) + "}"
        lines.append(f"x{i} := {literal}")
        rows = []
        for a, b in combinations_with_replacement(range(5), 2):
            view = values[a:b]
            for target in range(-3, 4):
                pos = next((j for j, value in enumerate(view) if value >= target), len(view))
                present = int(target in view)
                rows.append((a, b, target, pos))
                lines.append(f"probe(x{i},{a},{b},{target})")
                answers.extend([(view, target, "position", pos), (view, target, "found", present)])
        searches += len(rows)
        verify_positions(path, literal, rows)
        verify_end(path, literal)
        lines.extend([f"y{i} := seq.Clone(x{i}[1:3])", f"end{i}, _ := seq.BinarySearch(y{i},4)",
                      f"y{i} = append(y{i},4)", f"println(y{i}[end{i}])"])
        answers.append((values, "appended element", 4))
    path.write_text("\n".join(lines + ["}"]), encoding="utf-8")
    run_native(path, ir, exe, answers)
    print(f"insertion positions O0/O2: {searches} searches, {len(samples)} appends, "
          f"{2 * len(samples)} matching diagnostics and accepted controls")


def main():
    header = ['package main', 'import (strings "strings"; bytes "bytes")']
    for package, typ in (("strings", "string"), ("bytes", "[]byte")):
        header.append(f"func probe{package}(x &{typ}, a,b,c,d int) {{")
        header.extend(f"println({package}.{name}(x[a:b],x[c:d]))" for name in FUNCTIONS)
        header.append("}")
    calls = ["func main() {"]
    expected = []
    batches = 0
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="sequences-") as tmp:
        path, ir, exe = [Path(tmp) / name for name in ("test.gown", "test.ll", "test")]
        for i, item in enumerate(INPUTS):
            package, literal, rows = cases(item)
            for j in range(0, len(rows), 25):
                checks = [(f"seq.{op}(x[{a}:{b}],x[{c}:{d}])", want)
                          for (a, b, c, d), values in rows[j:j + 25]
                          for op, want in zip(FUNCTIONS, values)]
                static_checks(path, package, literal, checks)
                batches += 1
            calls.append(f"v{i} := {literal}")
            for bounds, values in rows:
                calls.append(f"probe{package}(v{i},{','.join(map(str, bounds))})")
                expected.extend((item, bounds, name, v) for name, v in zip(FUNCTIONS, values))
        path.write_text("\n".join(header + calls + ["}"]), encoding="utf-8")
        run_native(path, ir, exe, expected)
        edited_bytes(path, ir, exe)
        sparse_searches(path, ir, exe)
        partial_searches(path, ir, exe)
        partial_comparisons(path, ir, exe)
        nested_checks(path, ir, exe)
        integer_checks(path, ir, exe)
        permutation_checks(path, ir, exe, "Reverse", (-7, 3, 11, -2), reversed)
        high = 2**63 - 1
        permutation_checks(path, ir, exe, "Sort", (high, high, -(2**63), -11), sorted)
        insertion_checks(path, ir, exe)

    print(f"sequence results O0/O2: {len(expected)} static and dynamic results, "
          f"{batches} matching diagnostics and accepted controls")


if __name__ == "__main__":
    main()
