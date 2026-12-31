"""Guide bounded, source-level compiler consistency tests with LLVM guard hits."""
import argparse
import json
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
    "examples/service.gown", "examples/tcp.gown", "tests/stress/load.gown",
    "tests/data/json/shapes.gown", "tests/data/net/deadlines.gown", "tests/data/net/service.gown",
    "examples/copy-file.gown", "tests/data/net/large.gown",
    "examples/interfaces.gown", "tests/pass/go-copy-buffer.gown",
    "tests/fail/interface-escape.gown", "tests/fail/interface-mode.gown",
    "examples/generic-records.gown", "tests/fail/record-compare.gown",
    "tests/fail/record-args.gown", "tests/fail/exchange-loan.gown",
    "examples/names.gown",
    "tests/pass/map-growth.gown",
    "tests/pass/map-numeric.gown",
    "tests/pass/map-owned-key.gown",
    "tests/pass/go-map-copy.gown",
    "tests/pass/map-records.gown",
    "tests/fail/map-entry.gown",
    "tests/fail/map-key-moved.gown",
    "tests/fail/map-range.gown",
    "tests/fail/map-take.gown",
    "tests/fail/map-value.gown",
    "tests/fail/map-bounds.gown",
    "examples/owners.gown", "examples/nested.gown", "tests/pass/go-clone.gown",
    "tests/pass/owner-growth.gown", "tests/pass/owner-replace.gown", "tests/pass/owner-queue.gown",
    "tests/fail/owner-field.gown", "tests/fail/owner-loan.gown",
    "tests/fail/owner-hole.gown", "tests/fail/owner-take.gown",
    "examples/floats.gown", "examples/decimal.gown", "tests/pass/go-decimals.gown", "tests/pass/go-formats.gown", "tests/pass/float-owner.gown",
    "tests/fail/fractional-int.gown", "tests/fail/float-mask.gown",
    "examples/packets.gown", "tests/fail/packet-short.gown",
    "examples/widths.gown", "tests/fail/byte-width.gown", "tests/fail/signed-width.gown",
    "examples/bits.gown", "tests/fail/negative-shift.gown",
    "tests/pass/group-generic.gown",
    "tests/pass/defer-loop.gown", "tests/fail/defer-nested.gown",
    "examples/wait-group.gown", "tests/fail/group-writer.gown", "tests/fail/group-copy.gown",
    "examples/closure.gown", "tests/fail/capture-owner.gown", "tests/fail/capture-borrow.gown",
    "examples/defer.gown", "tests/fail/defer-owner.gown", "tests/fail/defer-loan.gown",
    "examples/cancel.gown", "tests/pass/deadlines.gown",
    "tests/fail/cancel-close.gown", "tests/fail/cancel-move.gown",
    "examples/select.gown", "tests/pass/select-workers.gown", "tests/pass/select-owners.gown",
    "tests/fail/select-moved.gown", "tests/fail/select-default.gown",
    "examples/channels.gown", "tests/pass/channel-queue.gown",
    "examples/worker.gown", "tests/pass/channel-workers.gown",
    "examples/channel-transfer.gown", "tests/pass/channel-payloads.gown",
    "tests/fail/channel-moved.gown", "tests/fail/channel-loan.gown",
    "tests/fail/channel-direction.gown", "tests/fail/channel-closed.gown",
    "tests/fail/byte-pattern-suffix.gown",
    "tests/fail/byte-prefix-order.gown",
    "tests/fail/byte-known-suffix.gown",
    "tests/fail/byte-join.gown",
    "tests/fail/byte-copy-hole.gown",
    "tests/fail/binary-neighbor.gown",
    "tests/fail/append-length-limit.gown", "tests/fail/append-saved-end.gown",
    "examples/append-word.gown", "tests/fail/binary-append-loan.gown",
    "examples/write-word.gown", "tests/fail/binary-write-short.gown",
    "examples/byte-order.gown", "tests/fail/binary-short.gown", "tests/fail/binary-value.gown",
    "tests/fail/byte-pattern-count.gown",
    "tests/fail/byte-sparse-trim.gown",
    "tests/fail/byte-sparse-search.gown",
    "tests/fail/byte-copy-neighbor.gown",
    "tests/fail/byte-copy-search.gown",
    "tests/fail/byte-append-search.gown", "tests/fail/byte-append-range.gown",
    "tests/fail/byte-edit-search.gown",
    "tests/fail/byte-append.gown",
    "tests/fail/byte-neighbor.gown",
    "tests/fail/sort-zero.gown",
    "tests/fail/reverse-zero.gown",
    "tests/fail/callback-ambiguous.gown", "tests/fail/callback-conflict.gown",
    "tests/fail/copy-int-prefix.gown",
    "tests/fail/element-call.gown",
    "tests/fail/slice-join.gown",
    "tests/fail/binary-end.gown",
    "tests/fail/int-compare.gown",
    "tests/fail/int-search.gown",
    "tests/fail/append-value.gown",
    "tests/fail/int-slice-value.gown",
    "tests/fail/range-zero.gown",
    "examples/callback-inference.gown", "examples/boolean-callbacks.gown",
    "examples/generic-transform.gown",
    "tests/fail/generic-callback-input.gown",
    "examples/generic-predicate.gown",
    "tests/fail/generic-predicate.gown",
    "examples/explicit-callbacks.gown",
    "tests/fail/explicit-callback.gown",
    "tests/fail/abi-predicate-result.gown",
    "tests/fail/abi-bool-borrow.gown",
    "tests/fail/copy-byte-value.gown",
    "tests/pass/zero-int.gown",
    "tests/fail/zero-int.gown",
    "tests/fail/zero-count-end.gown",
    "tests/fail/zero-search.gown",
    "tests/pass/zero-byte.gown",
    "tests/fail/zero-byte.gown",
    "tests/fail/search-nested.gown",
    "tests/fail/search-full.gown",
    "tests/fail/search-self.gown", "tests/fail/compare-self.gown",
    "tests/fail/pattern-length.gown", "tests/fail/pattern-longer.gown",
    "tests/fail/pattern-count.gown", "tests/fail/pattern-order.gown",
    "tests/fail/pattern-miss.gown", "tests/fail/pattern-end.gown",
    "tests/fail/search-miss.gown", "tests/fail/search-split.gown",
    "examples/index-byte.gown", "tests/fail/index-byte-high.gown", "tests/fail/index-byte-low.gown",
    "tests/pass/byte-values.gown", "tests/fail/byte-index-value.gown",
    "tests/fail/byte-divisor.gown", "tests/fail/text-byte-value.gown",
    "tests/pass/trim-bytes-update.gown", "tests/fail/trim-bytes-end.gown",
    "examples/trim-bytes.gown", "tests/fail/trim-bytes-loan.gown", "tests/fail/trim-bytes-write.gown",
    "examples/trim-space.gown", "tests/fail/trim-space-loan.gown", "tests/fail/trim-space-end.gown",
    "examples/text-slices.gown", "tests/pass/text-path.gown",
    "tests/fail/text-split.gown", "tests/fail/text-slice-return.gown", "tests/fail/text-slice-mutation.gown",
    "examples/text-views.gown", "tests/fail/text-view-local.gown",
    "tests/fail/text-view-loan.gown", "tests/fail/text-view-temporary.gown",
    "examples/switch.gown", "tests/pass/switch-cleanup.gown",
    "tests/fail/switch-default.gown", "tests/fail/switch-case.gown",
    "tests/fail/switch-return.gown", "tests/fail/switch-move.gown",
    "examples/short-circuit.gown", "tests/pass/short-cleanup.gown", "tests/fail/short-move.gown",
    "examples/compare-func.gown", "tests/fail/compare-func-loan.gown",
    "examples/predicate-search.gown", "tests/fail/predicate-loan.gown",
    "examples/predicates.gown", "tests/fail/predicate-result.gown",
    "tests/pass/clone-subranges.gown", "tests/fail/clone-subrange.gown",
    "tests/pass/clone-bounds.gown", "tests/fail/clone-bounds.gown",
    "examples/string-clone.gown", "tests/fail/string-clone-loan.gown",
    "examples/stable-sort.gown", "tests/fail/stable-loan.gown",
    "examples/comparator.gown", "tests/fail/comparator-loan.gown",
    "tests/fail/callback-eighth.gown", "tests/fail/callback-ninth.gown",
    "examples/multi-callbacks.gown", "tests/fail/callback-fourth.gown",
    "examples/string-search.gown", "tests/fail/string-search-loan.gown",
    "examples/atoi.gown", "tests/fail/atoi-moved.gown",
    "examples/if-results.gown", "tests/fail/if-result-scope.gown",
    "examples/discard-results.gown", "tests/fail/discard-all.gown",
    "examples/binary-search.gown", "tests/fail/search-loan.gown",
    "examples/division.gown", "tests/fail/divide-zero.gown", "tests/fail/remainder-zero.gown",
    "tests/fail/offset-array.gown", "tests/fail/bound-limit.gown",
    "tests/fail/wide-size.gown", "tests/fail/narrow-end.gown",
    "tests/fail/reduced-size.gown", "tests/fail/reduced-capacity.gown",
    "tests/fail/make-offset.gown", "tests/fail/make-order.gown", "tests/fail/saved-allocation.gown",
    "tests/fail/offset-end.gown", "tests/fail/offset-size.gown",
    "tests/fail/make-size.gown", "tests/fail/make-capacity.gown", "tests/fail/capacity-source.gown",
    "tests/fail/capacity-index.gown", "tests/fail/make-end.gown", "tests/fail/saved-length.gown", "tests/fail/clone-end.gown",
    "tests/pass/map-join.gown", "tests/fail/map-join.gown",
    "tests/pass/map-min.gown", "tests/fail/map-min-index.gown", "tests/fail/map-min-length.gown",
    "tests/pass/map-end.gown", "tests/fail/map-end.gown",
    "tests/pass/map-partial.gown", "tests/fail/map-partial.gown",
    "tests/fail/map-copy-size.gown",
    "tests/pass/map-bounds.gown", "tests/fail/map-index.gown", "tests/fail/map-divisor.gown",
    "examples/map-predicate.gown", "tests/fail/map-predicate-result.gown",
    "examples/copy-string.gown", "tests/fail/copy-string.gown",
    "examples/range-arrays.gown", "tests/fail/range-array.gown",
    "tests/pass/returned-bounds.gown", "tests/fail/returned-bounds.gown", "tests/fail/returned-tail.gown", "tests/fail/returned-minimum.gown",
    "tests/fail/prefix-argument.gown", "tests/fail/interval-arguments.gown", "tests/fail/window-size.gown",
    "examples/mutable-slices.gown", "tests/fail/mutable-slice.gown", "tests/fail/mutable-conflict.gown",
    "tests/fail/slice-offset.gown", "examples/subranges.gown", "tests/fail/slice-bounds.gown", "tests/fail/slice-borrow.gown",
    "examples/range.gown", "tests/pass/range-cleanup.gown", "tests/fail/range-loan.gown",
    "examples/copy.gown", "tests/fail/copy-alias.gown", "tests/fail/copy-end.gown",
    "examples/map-copy.gown", "tests/fail/map-copy-alias.gown",
    "examples/map-equal.gown", "tests/fail/map-equal-move.gown",
    "examples/map-clone.gown", "tests/fail/map-clone-loan.gown",
    "examples/extrema.gown", "tests/fail/empty-min.gown",
    "examples/compare.gown", "tests/fail/compare-constraint.gown",
    "examples/generic-forward.gown", "tests/fail/generic-forward.gown",
    "examples/generic-inputs.gown", "tests/fail/generic-input-alias.gown",
    "examples/generic-results.gown", "tests/fail/generic-result.gown",
    "examples/generic-locals.gown", "tests/fail/generic-local.gown",
    "examples/generic-callbacks.gown", "tests/fail/generic-callback.gown",
    "examples/callback-events.gown", "tests/fail/callback-void.gown",
    "tests/fail/abi-array-alias.gown",
    "examples/deferred-cleanup.gown", "tests/fail/close-reserved.gown",
    "tests/pass/close-paths.gown", "tests/fail/close-loan.gown",
    "tests/fail/array-index.gown", "tests/fail/record-value.gown",
    "examples/json-uint32.gown",
    "examples/conversions.gown", "tests/fail/narrow-known.gown",
    "examples/named-results.gown", "tests/fail/result-moved.gown", "tests/fail/result-shadow.gown",
    "examples/constant-groups.gown", "tests/fail/const-repeat.gown",
    "examples/constants.gown", "tests/fail/const-cycle.gown", "tests/fail/const-index.gown",
    "examples/bytes.gown", "tests/fail/bytes-reset.gown",
    "examples/type-sets.gown", "tests/fail/set-duplicate.gown",
    "tests/pass/callback-order.gown", "tests/fail/callback-forward.gown",
    "examples/mixed-fields.gown", "tests/fail/abi-field-loan.gown",
    "examples/cleanup.gown", "tests/pass/drop-fields.gown", "tests/fail/drop-direct.gown",
    "examples/arrays.gown", "examples/fields.gown", "examples/buffers.gown",
    "tests/pass/view-results.gown", "examples/views.gown", "examples/maps.gown", "examples/http.gown",
    "examples/sql.gown", "examples/callbacks.gown", "examples/generic-borrows.gown",
    "examples/file-record.gown", "examples/imports.gown", "examples/first-line.gown", "tests/pass/uint32.gown",
    "tests/pass/utf8.gown", "tests/fail/writer-escape.gown", "tests/fail/abi-alias.gown",
    "tests/fail/view.gown", "tests/fail/generic-alias.gown",
]
TOKENS = ("", "switch ", "case ", "default:", "break", "continue", "&&", "||", "/", "%", "0", "-1", "4294967296", "true", "&", "&mut ", "go ", "[0]", "[:]",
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
    parts = list(re.finditer(r"\b(?:[0-9]+|true|false)\b|&&|\|\||==|!=|<=|>=|[<>]", source))
    if not parts:
        return mutate(source, rng)
    token = rng.choice(parts)
    value = token.group()
    if value.isdigit():
        replacement = rng.choice(("0", "1", "255", "256", "4294967295", "9223372036854775807"))
    elif value in ("true", "false"):
        replacement = "false" if value == "true" else "true"
    elif value in ("&&", "||"):
        replacement = "||" if value == "&&" else "&&"
    else:
        replacement = rng.choice(("==", "!=", "<", "<=", ">", ">="))
    return source[:token.start()] + replacement + source[token.end():]


def mutate(source, rng):
    tokens = list(re.finditer(r"&mut |\w+|:=|&&|\|\||==|!=|[^\s]", source))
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


# The first source is the entry. The remaining pairs preserve mapping order,
# which is observable through a PackageDiagnostic's package index.
LOCAL = [
    ("main", ("counter", "math")),
    ("generic", ("values",)),
    ("records", ("tickets",)),
    ("callbacks", ("dispatch", "math")),
]


def local_cases():
    def example(stem):
        return (ROOT / "examples/local" / (stem + ".gown")).read_text(encoding="utf-8")

    yield (("", example("main")), ("demo/math", example("math")), ("demo/counter", example("counter")))
    yield (("", example("discovery")), ("values", example("values")))
    yield (("", example("regions")), ("demo/region", example("demo/region")),
           ("demo/window", example("demo/window")))
    yield (("", (ROOT / "examples/queue.gown").read_text(encoding="utf-8")),
           ("demo/queue", example("demo/queue")), ("demo/relay", example("demo/relay")))
    yield (("", (ROOT / "examples/streams.gown").read_text(encoding="utf-8")),
           ("demo/stream", example("demo/stream")))
    for entry, libraries in LOCAL:
        yield (("", example(entry)), *((f"demo/{lib}", example(lib)) for lib in libraries))


def save_case(directory, case):
    (directory / "input.gown").write_bytes(case[0][1].encode())
    paths = []
    for i, (path, source) in enumerate(case[1:]):
        (directory / f"package-{i}.gown").write_bytes(source.encode())
        paths.append(path)
    (directory / "paths.json").write_text(json.dumps(paths) + "\n", encoding="utf-8")


def load_case(directory):
    paths = json.loads((directory / "paths.json").read_bytes())
    case = [("", (directory / "input.gown").read_bytes().decode())]
    for i, path in enumerate(paths):
        case.append((path, (directory / f"package-{i}.gown").read_bytes().decode()))
    return tuple(case)


def failed(case, reason, error):
    directory = Path(tempfile.mkdtemp(prefix="failure-", dir=WORK))
    save_case(directory, case)
    (directory / "stderr.txt").write_bytes(error or b"")
    raise SystemExit(f"{reason}. Saved reproducer in {directory.relative_to(ROOT)}")


def evaluate(driver, case, expected=None, location=None):
    args, data = [driver], bytearray()
    for path, source in case[1:]:
        raw = source.encode()
        args.append(f"{path}={len(raw)}")
        data.extend(raw)
    data.extend(case[0][1].encode())
    try:
        run = subprocess.run(args, input=bytes(data), capture_output=True, timeout=5)
    except subprocess.TimeoutExpired as exc:
        failed(case, "compiler timeout", exc.stderr)
    if run.returncode not in (0, 2) or expected is not None and run.returncode != expected:
        failed(case, f"unexpected driver status {run.returncode}", run.stderr)
    if location is not None and run.stderr.strip() != location:
        failed(case, f"expected diagnostic in {location.decode()}", run.stderr)
    if not run.stdout or len(run.stdout) % 4:
        failed(case, "missing or incomplete coverage", run.stderr)
    hits = set(array("I", run.stdout))
    return run.returncode == 0, hits

def test(driver, cases, seed):
    rng = random.Random(seed)
    corpus, valid_cases, coverage = [], [], set()
    for path in SEEDS:
        case = (("", (ROOT / path).read_text(encoding="utf-8")),)
        valid, hits = evaluate(driver, case, 2 if "/fail/" in path else 0)
        if valid:
            valid_cases.append(case)
        corpus.append(case)
        coverage.update(hits)

    mapped = list(local_cases())
    for case in mapped:
        _, hits = evaluate(driver, case, 0)
        corpus.append(case)
        valid_cases.append(case)
        coverage.update(hits)
    # Exercise errors in the entry and both dependencies, including incomplete graphs.
    main, counter, math = next(case for case in mapped if case[1][0] == "demo/counter")
    entry, region, window = next(case for case in mapped if case[1][0] == "demo/region")
    for invalid, location in [
        ((("", entry[1].replace("println(len(sorted))", "data[1]++")), region, window), b"entry"),
        ((entry, (region[0], region[1].replace("head[1:]", "head[1:4]")), window), b"package 0"),
        ((entry, region, (window[0], window[1].replace("return src[:3]",
                                                      "local := []byte{1}; return local[:]"))), b"package 1"),
        ((("", main[1].replace("&mut n", "n")), counter, math), b"entry"),
        ((main, counter), b"package 0"),
        ((main, math), b"entry"),
        ((main, counter, (math[0], "package math\nfunc Add(\n")), b"package 1"),
        ((("", main[1].replace('m "demo/math"', 'm "demo/math"\n x "demo/math"')), counter, math), b"entry"),
        ((main, (counter[0], 'package counter\nimport "../math"\n'), math), b"package 0"),
        ((main, counter, (math[0], '// λ\r\npackage math\r\nimport "demo/counter"\r\n')), b"package 1"),
    ]:
        with tempfile.TemporaryDirectory(dir=WORK) as saved:
            save_case(Path(saved), invalid)
            restored = load_case(Path(saved))
            if restored != invalid:
                raise SystemExit("saved source or import ordering changed during replay")
            _, hits = evaluate(driver, restored, 2, location)
        corpus.append(invalid)
        coverage.update(hits)

    initial, seeds = len(coverage), len(corpus)
    accepted = dep_edits = entry_edits = 0
    for i in range(cases):
        # Reserve one round in four for a local package, alternating the
        # entry and dependencies. Mutate only one source in each candidate.
        if i % 4 == 1:
            case = rng.choice(mapped)
            slot = rng.randrange(1, len(case)) if i % 8 == 1 else 0
        else:
            case = rng.choice(valid_cases if i % 4 == 0 else corpus)
            slot = rng.randrange(len(case))
        if slot:
            dep_edits += 1
        elif len(case) > 1:
            entry_edits += 1
        edit = change_value if i % 4 == 0 else mutate
        path, source = case[slot]
        candidate = case[:slot] + ((path, edit(source, rng)),) + case[slot+1:]
        valid, hits = evaluate(driver, candidate)
        accepted += int(valid)
        if not hits.issubset(coverage):
            coverage.update(hits)
            corpus.append(candidate)
            if valid:
                valid_cases.append(candidate)
    print(f"coverage: {seeds} seeds, {cases} mutations "
          f"({accepted} accepted, {cases - accepted} rejected), "
          f"{entry_edits} mapped entry edits, {dep_edits} dependency edits, "
          f"{len(corpus) - seeds} retained, {initial} -> {len(coverage)} guards, seed {seed}")

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--cases", type=int, default=512)
    parser.add_argument("--seed", type=int, default=713)
    parser.add_argument("--replay", type=Path, help="recheck a saved input and its package mappings")
    args = parser.parse_args()
    if args.cases < 1:
        parser.error("--cases must be positive")
    WORK.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=WORK) as tmp:
        driver = build(Path(tmp))
        if args.replay:
            valid, hits = evaluate(driver, load_case(args.replay))
            status = "accepted" if valid else "rejected"
            print(f"replay: both compiler entry points {status} the input, {len(hits)} guards")
        else:
            test(driver, args.cases, args.seed)
