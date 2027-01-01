"""Keep the support matrix tied to pinned source, executable cases and diagnostics."""
import json
from pathlib import Path
import re
import sys

from desktop import PROGRAMS, FIXTURES, ERRORS, PASS, FAIL

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
from go_source import MANIFEST, require

CASES = "| Item | Status | Observable behavior | Desktop program | Rejection | First error |"
PACKAGES = "| Go packages | API lines | Review or deferral |"


def rows(text, heading):
    require(text.count(heading) == 1, f"expected one {heading}")
    body = text.split(heading)[1].strip().split("\n\n", 1)[0].splitlines()
    require(body and body[0].startswith("|---"), f"missing header rule for {heading}")
    for row in body[1:]:
        cells = row.strip("|").split(" | ")
        require(row.startswith("| ") and row.endswith(" |") and len(cells) == heading.count("|") - 1,
                f"malformed matrix row {row}")
        yield [cell.strip() for cell in cells]


def fixture(link):
    m = re.fullmatch(r"\[[^\]]+\]\(\.\./([a-z0-9_./-]+\.gown)\)", link)
    require(m, f"expected a runnable Gown source, got {link}")
    return m[1]


def check(text, pin):
    programs = {f"examples/{name}.gown" for name in PROGRAMS}
    programs.update(f"tests/pass/{name}.gown" for name in FIXTURES)
    failures = {f"tests/fail/{name}.gown": FAIL[name] for name in ERRORS}
    items = set()
    for upstream, status, behavior, success, failure, error in rows(text, CASES):
        key = upstream[1:3]
        require(key in pin["items"] and key not in items, f"unknown or repeated work item {key}")
        source = f"{pin['repository']}/blob/{pin['tag']}/{pin['items'][key]}"
        require(upstream == f"[{key}]({source})", f"incorrect Go source for {key}")
        require(status in ("Supported", "Adapted") and behavior, f"missing scope for {key}")
        good, bad = fixture(success), fixture(failure)
        require(good in programs and good in PASS and (ROOT / good).is_file(),
                f"no desktop execution for {good}")
        require(bad in failures and (ROOT / bad).is_file(), f"no desktop rejection for {bad}")
        line, code = failures[bad]
        require(error == f"{code} at {line}", f"diagnostic drift for {bad}")
        items.add(key)
    require(set("03 06 08 09 10 11 13 14 15 16 17 18 19 21 22 23 24 25 26 27".split()) <= items,
            "incomplete release matrix")

    found = set()
    counts = pin["apiLines"]
    for packages, count, scope in rows(text, PACKAGES):
        names = re.findall(r"`([^`]+)`", packages)
        require(names and scope and packages == " ".join(f"`{n}`" for n in names),
                f"missing package scope for {packages}")
        for name in names:
            require(name in counts and name not in found, f"unknown or duplicate package {name}")
            found.add(name)
        require(count == str(sum(counts[n] for n in names)), f"wrong API line count for {packages}")
    require(found == set(counts), f"unclassified packages {set(counts) - found}")
    return len(items), len(found)


def main():
    text = (ROOT / "docs/compatibility.md").read_text(encoding="utf-8")
    pin = json.loads(MANIFEST.read_text(encoding="utf-8"))
    pairs, paths = check(text, pin)
    for before, after in [
        ("[go-multi](../tests/pass/go-multi.gown)", "`import io`"),
        ("../tests/pass/go-multi.gown", "../library/io/copy.gown"),
        ("../tests/fail/multi-source.gown", "../tests/pass/go-multi.gown"),
        ("E201 at 9", "E201 at 8"),
        ("`bytes` `strings` | 2", "`bytes` `strings` | 1"),
        ("`bytes` `strings` | 2", "`bytes` `bytes` | 2"),
        ("`bytes` `strings` | 2", "`bytes` | 1"),
    ]:
        assert before in text
        try:
            check(text.replace(before, after, 1), pin)
        except ValueError:
            continue
        raise AssertionError(f"invalid matrix accepted after replacing {before}")
    print(f"Support matrix: {pairs} desktop pairs, {paths} API package paths, 7 invalid edits rejected")


if __name__ == "__main__":
    main()
