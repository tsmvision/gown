"""Validate the active Gown work list against a pinned Go source tree."""

import argparse
from collections import Counter
import json
from pathlib import Path
import re
import subprocess

from release_id import release_id

ROOT = Path(__file__).resolve().parents[1]
PLAN = ROOT / "docs/go-implementation-plan.md"
TAG = "go1.27.5"
COMMIT = "f5502b774a978526436e7e00b1ddcdd37467d183"
TREE = "7a033dbb44ce2db730b1f2c75706bd1faa8ccdeb"
MANIFEST = ROOT / "upstream" / TAG / "source.json"

# Entry points appear in the work list. These companion sources include
# the corresponding tests, implementation details and distribution notices.
COMPANIONS = (
    "LICENSE",
    "PATENTS",
    "src/bytes/buffer.go",
    "src/bytes/buffer_test.go",
    "src/cmd/cgo/internal/test/cgo_test.go",
    "src/cmd/cgo/out.go",
    "src/cmd/compile/README.md",
    "src/cmd/compile/internal/syntax/parser.go",
    "src/cmd/compile/internal/syntax/parser_test.go",
    "src/cmd/compile/internal/syntax/scanner_test.go",
    "src/cmd/compile/internal/types2/assignments.go",
    "src/cmd/compile/internal/types2/decl.go",
    "src/cmd/compile/internal/types2/expr.go",
    "src/cmd/compile/internal/types2/literals.go",
    "src/cmd/go/internal/load/pkg_test.go",
    "src/encoding/json/decode_test.go",
    "src/encoding/json/v2_decode_test.go",
    "src/internal/goversion/goversion.go",
    "src/internal/mediatype/mediatype.go",
    "src/internal/mediatype/mediatype_test.go",
    "src/internal/strconv/atoi_test.go",
    "src/internal/strconv/itoa.go",
    "src/internal/strconv/itoa_test.go",
    "src/internal/types/testdata/fixedbugs/issue50427a.go",
    "src/internal/types/testdata/spec/assignability.go",
    "src/io/io_test.go",
    "src/io/multi_test.go",
    "src/mime/mediatype.go",
    "src/mime/multipart/multipart.go",
    "src/mime/multipart/multipart_test.go",
    "src/net/http/request.go",
    "src/net/http/response.go",
    "src/net/http/serve_test.go",
    "src/net/http/transfer.go",
    "src/net/http/transport_test.go",
    "src/os/os_test.go",
    "src/path/filepath/path.go",
    "src/runtime/chan_test.go",
    "src/runtime/malloc_test.go",
    "src/runtime/proc_test.go",
    "src/runtime/slice_test.go",
    "src/strconv/number.go",
    "src/testing/benchmark_test.go",
    "src/time/time.go",
    "src/unicode/graphic.go",
    "src/unicode/letter.go",
    "src/unicode/utf8/utf8.go",
    "src/unicode/utf8/utf8_test.go",
    "test/chan/select.go",
    "test/defer.go",
    "test/escape.go",
)


def require(condition, message):
    if not condition:
        raise ValueError(message)


def read_plan(text):
    stage = 0
    tasks = {}
    reviews = []
    for line in text.splitlines():
        if line.startswith("## Stage "):
            stage += 1
            require(line.startswith(f"## Stage {stage}. ") and len(tasks) == (stage - 1) * 4,
                    f"invalid stage order near {line}")
        if line.startswith("**Review after item "):
            require(len(tasks) == stage * 4, "review precedes its deliverables")
            reviews.append(line)
        if not re.match(r"^\| [0-9]", line):
            continue
        cols = line.strip("|").split(" | ")
        require(len(cols) == 6, f"malformed work item {line}")
        number, scope, source, target, positive, boundary = (c.strip() for c in cols)
        require(stage and number == f"{len(tasks) + 1:02d}" and len(tasks) < stage * 4,
                f"missing or out-of-order work item {number}")
        require(scope and positive and boundary and positive != boundary,
                f"incomplete checks for item {number}")
        for entry in (source, target):
            require(re.fullmatch(r"`[a-zA-Z0-9_./-]+`", entry) and ".." not in entry
                    and not entry.startswith("`/"), f"invalid path {entry}")
        dest = (ROOT / target[1:-1]).resolve()
        require(dest.is_relative_to(ROOT) and dest.is_file(), f"missing Gown entry point {target}")
        tasks[number] = source[1:-1]
    require(stage == 8 and len(tasks) == 32, "expected 8 stages and 32 work items")
    require(reviews == [f"**Review after item {i:02d}**" for i in range(4, 33, 4)],
            "missing or repeated stage review")
    return tasks


def generate(mirror, tasks):
    mirror = mirror.resolve()
    require(mirror.is_relative_to(ROOT) and mirror.is_dir(), "use a Go checkout inside the project")

    def git(*args):
        return subprocess.check_output(["git", "-C", mirror, *args], timeout=60)

    # The mirror can be bare or a detached checkout of the exact tag.
    bare = git("rev-parse", "--is-bare-repository").strip() == b"true"
    ref = "refs/tags/" + TAG if bare else "HEAD"
    revision = git("rev-parse", ref + "^{commit}").decode().strip()
    require(revision == COMMIT, f"wrong upstream revision {revision}")
    require(git("rev-parse", COMMIT + "^{tree}").decode().strip() == TREE,
            "unexpected Go source tree")
    require(git("show", COMMIT + ":VERSION").splitlines()[0].decode() == TAG,
            "upstream VERSION first line differs")
    for notice in ("LICENSE", "PATENTS"):
        require(git("show", COMMIT + ":" + notice) == (ROOT / "library/slices" / notice).read_bytes(),
                f"upstream {notice} differs from the bundled notice")
    files = sorted(set(tasks.values()).union(COMPANIONS))
    entries = git("ls-tree", "-r", "-z", COMMIT, "--", *files)
    blobs = {}
    for entry in entries.split(b"\0"):
        if entry:
            meta, path = entry.decode().split("\t", 1)
            mode, kind, oid = meta.split()
            require(kind == "blob" and mode in ("100644", "100755"), f"not a source file {path}")
            blobs[path] = oid
    require(sorted(blobs) == files, f"missing sources {set(files) - set(blobs)}")
    records = git("show", COMMIT + ":" + tasks["04"]).decode().splitlines()
    counts = Counter()
    for record in records:
        match = re.match(r"pkg ([^, ]+), ", record)
        require(match, f"unexpected Go API record {record!r}")
        counts[match[1]] += 1
    return dict(repository="https://github.com/golang/go", tag=TAG, commit=COMMIT,
                tree=TREE, items=tasks, blobs=blobs, apiLines=dict(sorted(counts.items())))


def validate(data, tasks):
    require(release_id() == data["tag"] == TAG and data["commit"] == COMMIT
            and data["tree"] == TREE and data["repository"] == "https://github.com/golang/go",
            "release ID or Go source pin differs")
    require(tasks == data["items"], "work item and pinned source mapping differ")
    counts = data["apiLines"]
    require(len(counts) == 24 and all(type(n) is int and n > 0 for n in counts.values())
            and sum(counts.values()) == 317, "unexpected API inventory for go1.27.5")
    require(set(data["blobs"]) == set(tasks.values()).union(COMPANIONS),
            "source inventory differs from work list")
    require(all(re.fullmatch("[0-9a-f]{40}", oid) for oid in data["blobs"].values()),
            "invalid Go blob ID")


def check_markers(read):
    """A renamed branch, manual or CI checkout must match the selected source."""
    for path, marker in (
        ("docs/go-implementation-plan.md", f"# Gown implementation plan for {TAG}"),
        ("docs/release-notes.md", f"# {TAG}"),
        ("docs/gown-one-page.md", f"**Version {TAG}**"),
        ("docs/gown-one-page.html", f'<span class="version">{TAG}</span>'),
        ("docs/go-release-progress.md", f"| Target | `{TAG}`"),
        (".github/workflows/desktop.yml", f"          ref: {TAG}"),
    ):
        text = read(path)
        if path.endswith(".yml") or marker.startswith("# "):
            require(text.splitlines().count(marker) == 1, f"{path} has a stale version")
        else:
            require(text.count(marker) == 1, f"{path} has a stale version")


def check_plan():
    check_markers(lambda path: (ROOT / path).read_text(encoding="utf-8"))
    tasks = read_plan(PLAN.read_text(encoding="utf-8"))
    data = json.loads(MANIFEST.read_text(encoding="utf-8"))
    validate(data, tasks)
    print(f"{TAG} at {COMMIT[:12]}, {len(tasks)} work items, 8 reviews, {len(data['blobs'])} source files")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mirror", type=Path, help="verify a Git source tree under this project")
    parser.add_argument("--write", action="store_true", help="regenerate the pinned manifest")
    args = parser.parse_args()
    if args.write and args.mirror is None:
        parser.error("--write requires --mirror")
    if args.mirror:
        tasks = read_plan(PLAN.read_text(encoding="utf-8"))
        data = generate(args.mirror, tasks)
        validate(data, tasks)
        from unicode_tables import sync
        source = subprocess.check_output(["git", "-C", args.mirror, "show", COMMIT + ":src/unicode/tables.go"],
                                         encoding="utf-8", timeout=60)
        sync(ROOT, source, args.write)
        if args.write:
            MANIFEST.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
        require(data == json.loads(MANIFEST.read_text(encoding="utf-8")), "source manifest drift")
        print("Verified Go commit, tree, version, license, patent grant and source blob IDs")
    check_plan()


if __name__ == "__main__":
    main()
