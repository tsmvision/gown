"""Pin Go's public desktop package trees and direct public dependencies."""
import argparse
import json
from pathlib import Path
import subprocess

from go_source import COMMIT, ROOT, TAG, TREE, require

INVENTORY = ROOT / "upstream" / TAG / "stdlib.json"
TARGETS = ("darwin-arm64", "linux-amd64", "windows-amd64")


def check(mirror=None):
    index = json.loads(INVENTORY.read_text(encoding="utf-8"))
    require((index["tag"], index["commit"], index["tree"]) == (TAG, COMMIT, TREE),
            "standard library source does not match the compiler")
    require(index["targets"] == list(TARGETS), "standard library target list differs")
    require((ROOT / "src/gown.mod").read_text(encoding="utf-8") == "module std\n",
            "the standard module must be named std")
    packages = index["packages"]
    require(len(packages) == 180, "review the public package inventory for this Go tag")
    for path, item in packages.items():
        require(not {"builtin", "internal", "vendor"}.intersection(path.split("/")),
                f"private package in inventory: {path}")
        require(item["imports"] == sorted(set(item["imports"])) and set(item["imports"]) <= packages.keys(),
                f"invalid dependencies for {path}")
    if mirror:
        require(source_ids(mirror, packages) == index["sourceIDs"], "upstream package tree drift")
    print(f"{TAG} standard library: {len(packages)} public paths on {len(TARGETS)} targets")


def source_ids(mirror, packages):
    mirror = mirror.resolve()
    require(mirror.is_relative_to(ROOT) and mirror.is_dir(), "use a project-local Go mirror")

    def git(*args):
        return subprocess.check_output(["git", "-C", mirror, *args], text=True, timeout=60).strip()

    ref = "refs/tags/" + TAG if git("rev-parse", "--is-bare-repository") == "true" else "HEAD"
    require(git("rev-parse", ref + "^{commit}") == COMMIT and git("rev-parse", ref + "^{tree}") == TREE,
            "wrong Go source revision")
    # The compiler embeds the pinned, uncompressed IANA archive. Compare
    # the exact Git blob, including the local ZIP headers used by Gown.
    for name in ("zoneinfo.zip", "README"):
        expected = git("rev-parse", COMMIT + ":lib/time/" + name)
        actual = git("hash-object", "--no-filters", ROOT / "src/time/tzdata" / name)
        require(expected == actual, f"lib/time/{name} differs from {TAG}")
    entries = git("ls-tree", "-r", "-t", COMMIT, "--", "src").splitlines()
    ids = {entry.split("\t", 1)[1]: entry.split("\t", 1)[0].split()[2] for entry in entries}
    paths = {"src/" + pkg for pkg in packages} | {"src/go.mod", "src/go.sum"}
    return {path: ids[path] for path in sorted(paths)}


def read_list(path):
    stream = path.read_text(encoding="utf-8").strip()
    decoder = json.JSONDecoder()
    packages = {}
    while stream:
        entry, n = decoder.raw_decode(stream)
        stream = stream[n:].lstrip()
        name = entry["ImportPath"]
        if not {"builtin", "internal", "vendor"}.intersection(name.split("/")):
            require(entry["Standard"] and name not in packages, f"invalid package {name}")
            packages[name] = set(entry.get("Imports", ()))
    return packages


def write(folder, mirror):
    require(folder.resolve().is_relative_to(ROOT), "use a project-local inventory directory")
    hosts = [read_list(folder / (host + ".json")) for host in TARGETS]
    paths = set(hosts[0])
    require(len(paths) == 180 and all(paths == set(host) for host in hosts),
            "review differences in the host package sets before updating")
    packages = {p: {"imports": sorted(paths & set.union(*(host[p] for host in hosts)))}
                for p in sorted(paths)}
    index = dict(tag=TAG, commit=COMMIT, tree=TREE, targets=TARGETS,
                 sourceIDs=source_ids(mirror, packages), packages=packages)
    INVENTORY.write_text(json.dumps(index, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mirror", type=Path)
    parser.add_argument("--write-from", type=Path)
    opts = parser.parse_args()
    if opts.write_from:
        if not opts.mirror:
            parser.error("--write-from requires --mirror")
        write(opts.write_from, opts.mirror)
    check(opts.mirror)
