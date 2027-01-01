"""Compare the frozen Gown baseline with the first two Go trees, offline."""
from collections import Counter
import csv
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
GO = ROOT / "target/go"
BASE = "6174b5e21e73714c63061e66efdbe180e1c5491d"
PATCH = "2fffba7fe19690e038314d17a117d6b87979c89f"
GOWN = "ca03753518510f85020ad01f94372dd147bbca83"
SOURCES = "compiler/gownc/src/sema/sources.rs"


def git(repo, *args):
    return subprocess.check_output(["git", "-C", repo, *args], encoding="utf-8")


def verify_tables():
    # Compare the historical port at the last pre-transition commit.
    def frozen(path):
        return git(ROOT, "show", "2d4b48d77d5abc4c3d1e72e6242424c1cfb90b31:" + path)

    upstream = git(GO, "show", PATCH + ":src/pkg/unicode/tables.go")
    port = frozen("compiler/gownc/src/unicode.rs")
    assert 'const Version = "6.0.0"' in upstream
    for symbol, name, size in [
        ("L", "LETTER", 100520),
        ("Nd", "DIGIT", 420),
        ("Ll", "LOWER", 1759),
        ("Lt", "TITLE", 31),
        ("Lu", "UPPER", 1436),
        ("M", "MARK", 1498),
        ("N", "NUMBER", 1100),
        ("P", "PUNCT", 598),
        ("S", "SYMBOL", 5508),
        ("Zs", "SPACING", 18),
    ]:
        source = upstream.split(f"var _{symbol} = &RangeTable{{")[1].split("\n}")[0]
        target = port.split(f"const {name}:")[1].split("];")[0]
        triples = r"(0x[0-9a-f]+), (0x[0-9a-f]+), ([0-9]+)"
        rows = re.findall(triples, source)
        assert rows == re.findall(triples, target)
        assert sum((int(b, 16) - int(a, 16)) // int(s) + 1 for a, b, s in rows) == size
        print(f"Unicode {symbol}: {len(rows)} ranges, {size} characters")

    cases = upstream.split("var _CaseRanges = []CaseRange{")[1].split("\n}")[0]
    source = re.findall(r"\{(0x\w+), (0x\w+), d\{([^}]+)\}\},", cases)
    table = frozen("compiler/gownc/src/llvm/unicode.ll")
    letter = frozen("library/unicode/letter.gown")
    rows = [tuple(map(int, re.findall(r"i32 (-?\d+)", line)))
            for line in table.splitlines() if line.startswith("  [5 x i32] [")]
    assert len(rows) == len(source) == len(cases.strip().splitlines()) == 258
    assert f"const caseRangeCount = {len(rows)}" in letter
    assert f"icmp ult i64 %row, {len(rows)}" in table
    for (lo, hi, delta), row in zip(source, rows):
        changes = [1114112 if d == "UpperLower" else int(d) for d in delta.split(", ")]
        assert row == (int(lo, 16), int(hi, 16), *changes)
    total = sum(row[1] - row[0] + 1 for row in rows)
    print(f"Unicode CaseRanges: {len(rows)} ranges, {total} characters")

    orbit = upstream.split("var caseOrbit = []foldPair{")[1].split("\n}")[0]
    source = re.findall(r"\{(0x\w+), (0x\w+)\},", orbit)
    body = letter.split("func SimpleFold(")[1].split("\n}")[0]
    pairs = re.findall(r"case (\d+):\s+return (\d+)", body)
    assert len(pairs) == len(orbit.strip().splitlines()) == 63
    assert [(int(a), int(b)) for a, b in pairs] == [(int(a, 16), int(b, 16)) for a, b in source]
    print(f"Unicode caseOrbit: {len(pairs)} special pairs")


def inventory():
    for repo, tag, commit in [(GO, "go1", BASE), (GO, "go1.0.1", PATCH), (ROOT, "v1.0.0", GOWN)]:
        if git(repo, "rev-parse", tag + "^{commit}").strip() != commit:
            raise SystemExit(f"Unexpected commit for {tag}")
    api = git(GO, "show", BASE + ":api/go1.txt")
    if api != git(GO, "show", PATCH + ":api/go1.txt"):
        raise SystemExit("Review API differences before sharing the inventory")
    registry = git(ROOT, "show", GOWN + ":" + SOURCES)
    bundled = registry.split("fn bundled(", 1)[1].split("\n}", 1)[0]
    imports = set(re.findall('"([a-z/]+)"', bundled))
    common, specific = Counter(), Counter()
    records = []
    for line_number, line in enumerate(api.splitlines(), 1):
        prefix, declaration = line.split(", ", 1)
        package, _, port = prefix.removeprefix("pkg ").partition(" ")
        (specific if port else common)[package] += 1
        # A shared package name tells us where to look. It never proves parity.
        if package in imports:
            review, owner = "review import", "compiler/gownc/src/sema/packages.rs"
        elif package == "testing":
            review, owner = "review test harness", "compiler/gownc/src/testing.rs"
        else:
            review, owner = "missing package", ""
        records.append((line_number, package, port.strip("()"), declaration, review, owner))
    counts = common + specific
    changes = [s.split("\t") for s in git(
        GO, "diff", "--no-renames", "--name-status", BASE, PATCH).splitlines()]
    assert (len(counts), len(records), sum(common.values()), sum(specific.values())) == (127, 24534, 6580, 17954)
    assert Counter(kind for kind, _ in changes) == {"A": 1, "M": 73}
    assert (len(imports & counts.keys()), imports - counts.keys()) == (17, {"cmp", "context", "maps", "slices"})
    return records, common, specific, changes


def main():
    records, common, specific, changes = inventory()
    verify_tables()
    out = ROOT / "target/go1-inventory"
    out.mkdir(parents=True, exist_ok=True)
    for name, headers, rows in [
        ("operations", ("api_line", "package", "port", "declaration", "initial_review", "gown_source"), records),
        ("packages", ("package", "common", "platform"),
         [(p, common[p], specific[p]) for p in sorted(common.keys() | specific.keys())]),
        ("changes", ("operation", "path"), changes),
    ]:
        with (out / (name + ".tsv")).open("w", encoding="utf-8", newline="") as stream:
            writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
            writer.writerow(headers)
            writer.writerows(rows)
        print(f"{name}: {len(rows)}")
    print("API records by starting point:", dict(Counter(row[4] for row in records)))


if __name__ == "__main__":
    main()
