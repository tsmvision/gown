"""Guide bounded, source-level compiler consistency tests with LLVM guard hits."""
import argparse
from array import array
import os
from pathlib import Path
import random
import re
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
WORK = ROOT / "target" / "fuzz"
RUSTC = os.getenv("RUSTC", "rustc")
CLANG = os.getenv("GOWN_CLANG", "clang")
SEEDS = [
    "examples/bytes.gown", "tests/fail/bytes-reset.gown",
    "examples/type-sets.gown", "tests/fail/set-duplicate.gown",
    "tests/pass/callback-order.gown", "tests/fail/callback-forward.gown",
    "examples/mixed-fields.gown", "tests/fail/abi-field-loan.gown",
    "examples/cleanup.gown", "tests/pass/drop-fields.gown", "tests/fail/drop-direct.gown",
    "examples/arrays.gown", "examples/fields.gown", "examples/buffers.gown",
    "examples/views.gown", "examples/maps.gown", "examples/http.gown",
    "examples/sql.gown", "examples/callbacks.gown", "examples/generic-borrows.gown",
    "examples/file-record.gown", "examples/imports.gown", "examples/first-line.gown", "tests/pass/uint32.gown",
    "tests/pass/utf8.gown", "tests/fail/writer-escape.gown", "tests/fail/abi-alias.gown",
    "tests/fail/view.gown", "tests/fail/generic-alias.gown",
]
TOKENS = ("", "0", "-1", "4294967296", "true", "&", "&mut ", "go ", "[0]", "[:]",
          " | uint32", "@drop(Release)", "uint32", "return", "(", ")", "//", "λ", "\0", '"', "\r\n")


def build(directory):
    driver = directory / "driver"
    library = directory / "libgownc.rlib"
    guards = directory / "guards.o"
    subprocess.run([CLANG, "-std=c11", "-O2", "-c", HERE / "guards.c", "-o", guards],
                   check=True, timeout=60)
    subprocess.run([RUSTC, "--edition=2021", "--crate-type=rlib", "--crate-name=gownc",
                    "-Ccodegen-units=1", "-Cpasses=sancov-module",
                    "-Cllvm-args=-sanitizer-coverage-level=3",
                    "-Cllvm-args=-sanitizer-coverage-trace-pc-guard",
                    ROOT / "compiler/gownc/src/lib.rs", "-o", library], check=True, timeout=120)
    subprocess.run([RUSTC, "--edition=2021", "--extern", f"gownc={library}",
                    "-C", f"link-arg={guards}", HERE / "driver.rs", "-o", driver],
                   check=True, timeout=60)
    return driver


def change_value(source, rng):
    # Keep most syntax intact so the checker and emitter see more valid bodies.
    parts = list(re.finditer(r"\b(?:[0-9]+|true|false)\b|==|!=|<=|>=|[<>]", source))
    if not parts:
        return mutate(source, rng)
    token = rng.choice(parts)
    value = token.group()
    if value.isdigit():
        replacement = rng.choice(("0", "1", "255", "256", "4294967295", "9223372036854775807"))
    elif value in ("true", "false"):
        replacement = "false" if value == "true" else "true"
    else:
        replacement = rng.choice(("==", "!=", "<", "<=", ">", ">="))
    return source[:token.start()] + replacement + source[token.end():]


def mutate(source, rng):
    tokens = list(re.finditer(r"&mut |\w+|:=|==|!=|[^\s]", source))
    if not tokens:
        return rng.choice(TOKENS)
    word = rng.choice(tokens)
    start, end = word.span()
    action = rng.randrange(5)
    if action == 0:
        # Reuse an identifier, literal or operator from the same function.
        replacement = rng.choice(tokens).group()
    elif action == 1:
        start = source.rfind("\n", 0, start) + 1
        stop = source.find("\n", end)
        end = len(source) if stop < 0 else stop + 1
        replacement = source[start:end] * rng.choice((0, 2))
    else:
        replacement = rng.choice(TOKENS)
        if action == 2:
            end = start
    return (source[:start] + replacement + source[end:])[:8192]


def failed(source, reason, error):
    directory = Path(tempfile.mkdtemp(prefix="failure-", dir=WORK))
    (directory / "input.gown").write_bytes(source.encode())
    (directory / "stderr.txt").write_bytes(error or b"")
    raise SystemExit(f"{reason}. Saved reproducer in {directory.relative_to(ROOT)}")


def evaluate(driver, source, expected=None):
    try:
        run = subprocess.run([driver], input=source.encode(), capture_output=True, timeout=5)
    except subprocess.TimeoutExpired as exc:
        failed(source, "compiler timeout", exc.stderr)
    if run.returncode not in (0, 2) or expected is not None and run.returncode != expected:
        failed(source, f"unexpected driver status {run.returncode}", run.stderr)
    if not run.stdout or len(run.stdout) % 4:
        failed(source, "missing or incomplete coverage", run.stderr)
    hits = set(array("I", run.stdout))
    return run.returncode == 0, hits


def test(driver, cases, seed):
    rng = random.Random(seed)
    corpus, valid_sources, coverage = [], [], set()
    for path in SEEDS:
        source = (ROOT / path).read_text()
        valid, hits = evaluate(driver, source, 2 if "/fail/" in path else 0)
        if valid:
            valid_sources.append(source)
        corpus.append(source)
        coverage.update(hits)
    initial = len(coverage)
    accepted = 0
    for i in range(cases):
        if i % 4 == 0:
            candidate = change_value(rng.choice(valid_sources), rng)
        else:
            candidate = mutate(rng.choice(corpus), rng)
        valid, hits = evaluate(driver, candidate)
        accepted += int(valid)
        if not hits.issubset(coverage):
            coverage.update(hits)
            corpus.append(candidate)
            if valid:
                valid_sources.append(candidate)
    print(f"coverage: {len(SEEDS)} seeds, {cases} mutations "
          f"({accepted} accepted, {cases - accepted} rejected), "
          f"{len(corpus) - len(SEEDS)} retained, {initial} -> {len(coverage)} guards, seed {seed}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--cases", type=int, default=512)
    parser.add_argument("--seed", type=int, default=713)
    args = parser.parse_args()
    if args.cases < 1:
        parser.error("--cases must be positive")
    WORK.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=WORK) as tmp:
        test(build(Path(tmp)), args.cases, args.seed)
