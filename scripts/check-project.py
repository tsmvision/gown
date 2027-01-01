"""Validate project instructions, local links and design data without running Gown."""

import json
import re
import statistics
import tomllib
from collections import Counter
from pathlib import Path

from package import archive_source
from go_source import check_plan

ROOT = Path(__file__).resolve().parents[1]
ROLES = ("architect", "frontend", "types", "memory", "llvm", "qa", "platform", "runtime")


def require(ok, reason):
    if not ok:
        raise SystemExit(reason)


def check_docs():
    guide = (ROOT / "AGENTS.md").read_text(encoding="utf-8")
    for role in ROLES:
        path = ROOT / ".codex" / "agents" / f"gown_{role}.toml"
        with path.open("rb") as stream:
            config = tomllib.load(stream)
        require(config.get("name") == path.stem, f"{path}: agent name mismatch")
        for key in ("description", "developer_instructions"):
            value = config.get(key)
            require(isinstance(value, str) and value.strip(), f"{path}: empty {key}")
        require(str(path.relative_to(ROOT)) in guide, f"AGENTS.md: missing {path.name}")

    docs = sorted(ROOT.glob("*.md")) + sorted((ROOT / "docs").glob("*.md"))
    docs.extend(sorted((ROOT / "docs/go-releases").glob("*.md")))
    docs.extend(sorted((ROOT / "docs/history/outputs").glob("*.md")))
    for doc in docs:
        content = doc.read_text(encoding="utf-8")
        # Smoke tests compile each marked example as a separate source file.
        if doc.relative_to(ROOT).as_posix() in {"README.md", "docs/gown-one-page.md", "docs/language.md"}:
            for block in re.finditer(r"`{3}(?:gown|library)\n(.*?)`{3}", content, re.S):
                line = content.count("\n", 0, block.start()) + 2
                require(re.match(r"(?:\s|//[^\n]*\n)*package\s", block[1]),
                        f"{doc}:{line}: standalone example needs a package declaration")
        # Go generic signatures can also contain the Markdown delimiter "](".
        prose = re.sub(r"```.*?```|`[^`\n]*`", "", content, flags=re.S)
        for link in re.findall(r"\[[^\]\n]*\]\(([^)]+)\)", prose):
            if link.startswith(("https://", "http://", "#")):
                continue
            dest = (doc.parent / link.split("#", 1)[0]).resolve()
            require(dest.is_relative_to(ROOT) and dest.exists(), f"{doc}: invalid link {link}")
            if doc.name == "gown-one-page.md":
                require(archive_source(dest.relative_to(ROOT).as_posix()),
                        f"{doc}: missing offline manual reference: {link}")
    grammar = re.compile(r"`{3}ebnf\n(.*?)`{3}", re.S)
    spec, manual = [(ROOT / "docs" / name).read_text(encoding="utf-8")
                    for name in ("language.md", "gown-one-page.md")]
    require(grammar.findall(spec) == grammar.findall(manual) and grammar.search(spec),
            "Grammar differs between the manual and language specification")
    # Catch a new production without an example before compiling the matrix.
    productions = set(re.findall(r"^([A-Za-z][A-Za-z0-9]*) +=", grammar.search(spec)[1], re.M))
    matrix = (ROOT / "docs/compatibility.md").read_text(encoding="utf-8")
    rows = matrix.split("| Area | Productions | Accepted | Rejected | Code |\n", 1)[1]
    covered = set()
    codes = set()
    for row in rows.splitlines()[1:]:
        if not row.startswith("| "):
            break
        covered.update(row.split("|")[2].split())
        codes.add(row.split("|")[-2].strip())
    diagnostics = (ROOT / "docs/diagnostics.md").read_text(encoding="utf-8")
    documented = set(re.findall(r"^\| `(E[0-9]{3})`", diagnostics, re.M))
    listed = set(re.findall(r"^- `(E[0-9]{3})`", manual, re.M))
    require(documented and listed == documented == codes,
            f"Diagnostic coverage differs in manual {sorted(documented ^ listed)} "
            f"or compatibility cases {sorted(documented ^ codes)}")
    covered.discard("—")
    require(productions and productions == covered,
            f"Check production coverage in compatibility.md: {sorted(productions ^ covered)}")
    print(f"project: {len(ROLES)} agent definitions, local links in {len(docs)} documents")


def check_release_archive():
    """Keep historical links intact without selecting a development target."""
    docs = ROOT / "docs"
    index = (docs / "go-release-index.md").read_text(encoding="utf-8")
    entries = []
    for row in index.splitlines():
        if not row.startswith("| 20"):
            continue
        date, label, _, comparison, _, _ = row[2:-2].split(" | ")
        version = comparison.rsplit("..", 1)[-1].removesuffix(")")
        anchor = version.replace(".", "")
        link = f"{date[:4]}.md#{anchor}"
        require(label == f"[`{version}`](go-releases/{link})", f"wrong release link for {version}")
        entries.append((version, link))
    plans = []
    for page in sorted((docs / "go-releases").glob("*.md")):
        for section in page.read_text(encoding="utf-8").split("\n## ")[1:]:
            name, _, body = section.partition("\n")
            plans.append((name, page.name + "#" + name.replace(".", ""), body))
    require(entries == [(name, link) for name, link, _ in plans], "release plan order differs from the index")
    ids = [name for name, _ in entries]
    require(len(ids) == len(set(ids)), "missing or repeated release identifier")
    for i, (name, _, body) in enumerate(plans):
        require(f"Branch `release/{name}`" in body and f"Tag `{name}`" in body, f"wrong branch or tag for {name}")
        if i + 1 < len(entries):
            following, link = entries[i + 1]
            require(f"Next [`{following}`]({link})" in body, f"wrong next release after {name}")
    print(f"archive: {len(ids)} historical release comparisons")


def check_baseline(case):
    """Reconstruct the Go comparison text, without changing the archived fixtures."""
    source = case["source"]
    name = case["id"]
    for edit in case["go_baseline"]["changes"]:
        require(source.count(edit["proposed"]) == 1, f"{name}: ambiguous Go change")
        source = source.replace(edit["proposed"], edit["go"])
    fixture = ROOT / "docs/history/work/reference/audit" / f"{name.lower()}.go"
    require(source == fixture.read_text(encoding="utf-8"), f"{name}: Go reference differs")
    calls = re.compile(r"\.([A-Za-z_]\w*)\(")
    require(calls.findall(source) == calls.findall(case["source"]), f"{name}: call order differs")
    return len(calls.findall(source))


def check_cases():
    data = json.loads((ROOT / "tests/contracts/go-api.json").read_text(encoding="utf-8"))
    require(data["language"] == "Gown" and data["status"] == "design_only", "unexpected API status")
    seen = set()
    counts = Counter()
    baselines = calls = 0
    for case in data["cases"]:
        name = case["id"]
        require(re.fullmatch(r"[A-Za-z]\w*", name) and name not in seen, f"invalid or duplicate ID {name}")
        seen.add(name)
        require(case["stage"] in data["stages"], f"{name}: unknown stage")
        require(case["profile"] in data["profiles"], f"{name}: unknown profile")
        require(case["source"].strip() and case["contract"].strip(), f"{name}: empty case")
        expect = case["expect"]
        counts[expect] += 1
        if expect == "reject":
            diagnostic = case["diagnostic"]
            lines = case["source"].splitlines()
            line = diagnostic["primary_line"]
            anchor = diagnostic["anchor"]
            require(diagnostic["category"] and 1 <= line <= len(lines), f"{name}: bad diagnostic")
            require(anchor and anchor in lines[line - 1], f"{name}:{line}: missing {anchor}")
        else:
            require(expect == "accept" and "diagnostic" not in case, f"{name}: invalid expectation")
        if "go_baseline" in case:
            calls += check_baseline(case)
            baselines += 1

    require(counts == {"accept": 14, "reject": 11}, f"unexpected 0.1 contract counts: {counts}")
    require((baselines, calls) == (6, 22), f"unexpected Go comparison: {baselines} samples, {calls} calls")
    print(f"design only: {len(seen)} cases (14 accept, 11 reject), {baselines} Go texts, {calls} calls")


def check_benchmarks():
    records = {
        "reference.json": (2_000_000, 2861036538996454506),
        "sort-reference.json": (10_000, 684431162646172940),
        "matrix-reference.json": (5_000, -4053430605867311104),
        "lookup-reference.json": (250_000, -475944711392454273),
        "sum-reference.json": (4096, -7981377345502052352),
        "text-reference.json": (100_000, 8858151659821770334),
        "allocate-reference.json": (100_000, -41085871570218318),
        "record-reference.json": (1_000_000, -6810760605019663011),
        "guard-reference.json": (1_000_000, 9132153006560513886),
        "window-reference.json": (250_000, -5135931415858928417),
        "words-reference.json": (250_000, -7359342544536105044),
    }
    memory = json.loads((ROOT / "tests/bench/rss-reference.json").read_bytes())
    require(memory["seed"] == 42 and memory["scope"] == "process" and memory["optimization"] == "O2",
            "wrong memory measurement inputs")
    peaks = memory["workloads"]
    require(len(peaks) == len(records), "wrong peak memory workload count")
    for file, (iterations, checksum) in records.items():
        record = json.loads((ROOT / "tests/bench" / file).read_bytes())
        require(record["seed"] == 42 and record["iterations"] == iterations,
                f"{file}: wrong benchmark input")
        require(record["checksum"] == checksum, f"{file}: unexpected benchmark result")
        if file == "allocate-reference.json":
            require(record["probe"] == {"allocations_per_kernel": iterations,
                                        "releases_per_kernel": iterations,
                                        "bytes_per_buffer": 1024},
                    f"{file}: wrong allocation or release counts")
        if file == "words-reference.json":
            require(record["probe"] == {"allocations_per_kernel": 1, "releases_per_kernel": 1,
                                        "bytes_per_buffer": 512},
                    f"{file}: wrong word buffer size or allocation counts")
        if file == "window-reference.json":
            require(record["probe"] == {"allocations_per_kernel": 2, "releases_per_kernel": 2,
                                        "bytes_per_buffer": 4096},
                    f"{file}: wrong buffer size or allocation counts")
        names = record["index_order"]
        stem = file.removesuffix("-reference.json") if file != "reference.json" else "kernel"
        peak = peaks[stem]
        require(peak["iterations"] == iterations and peak["checksum"] == checksum,
                f"{stem}: wrong memory measurement result")
        rss = peak["peak_rss_bytes"]
        require(set(rss) == set(names) and all(len(v) == 5 and all(type(n) is int and n > 0 for n in v)
                                               for v in rss.values()), f"{stem}: bad peak memory samples")
        require({k: statistics.median(v) for k, v in rss.items()} == peak["median_bytes"],
                f"{stem}: bad peak memory medians")
        samples = record["nanoseconds"]
        orders = record["orders"]
        require(names == ["Gown", "C", "C++", "Rust"], f"{file}: wrong implementation order")
        require(all(sorted(order) == list("0123") for order in orders), f"{file}: invalid run order")
        runs = len(orders) - record["warmups"]
        require(runs > 1 and 0 <= record["warmups"] < len(orders), f"{file}: invalid warmup count")
        require(set(samples) == set(names), f"{file}: missing timing data")
        medians = {}
        for name, times in samples.items():
            require(len(times) == runs and all(t > 0 for t in times), f"{file}: bad {name} samples")
            medians[name] = statistics.median(times)
            q1, _, q3 = statistics.quantiles(times)
            require(q3 - q1 == record["iqr_ns"][name], f"{file}: invalid {name} spread")
        require(medians == record["median_ns"], f"{file}: invalid medians")
        relative = {name: round(100 * (medians["Gown"] / medians[name] - 1), 2)
                    for name in names[1:]}
        require(relative == record["gown_difference_pct"], f"{file}: invalid comparison")
    print(f"benchmarks: verified timing and peak memory statistics for {len(records)} workloads")


if __name__ == "__main__":
    check_docs()
    check_plan()
    check_release_archive()
    check_cases()
    check_benchmarks()
