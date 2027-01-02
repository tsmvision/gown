"""Report the current package's position and source-level API coverage."""
import argparse
import json
from pathlib import Path
import re
import subprocess

from go_source import ROOT, TAG, require
from stdlib_inventory import INVENTORY

ORDER = ROOT / "docs/stdlib-order.json"
PROBES = ROOT / "tests/stdlib/api"


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def order(plan, paths):
    steps = plan["steps"]
    require([g["step"] for g in steps] == list(range(3, 15)), "unexpected library steps")
    queue = [p for group in steps for p in group["packages"]]
    require(sorted(queue) == sorted(paths), "expected each public package exactly once")
    require(plan["active"] in queue, "unknown active package")
    return queue


def referenced(probe, package):
    """Read explicit selectors in a single-import, compiler-checked probe."""
    source = probe.read_text(encoding="utf-8")
    require(re.findall(r'^import "([^"]+)"', source, re.M) == [package], "wrong import in API probe")
    aliases = dict(re.findall(r"^// adapter (\w+) (\S+)$", source, re.M))
    code = re.sub(r'//[^\n]*|"(?:\\.|[^"\\])*"', "", source)
    pkg = re.escape(package.split("/")[-1])
    symbols = set(re.findall(r"\b" + pkg + r"\.(\w+)", code))
    require(aliases.keys() <= symbols, "missing call to a Gown adapter")
    covered = {aliases.get(name, name) for name in symbols}
    receivers = re.findall(r"\bvar (\w+) " + pkg + r"\.(\w+)", code)
    # Interface receivers such as sync.Locker must be borrowed parameters.
    receivers.extend(re.findall(r"\b(\w+)\s+&(?:mut\s+)?" + pkg + r"\.(\w+)", code))
    for name, ty in receivers:
        methods = re.findall(r"\b" + re.escape(name) + r"\.(\w+)", code)
        covered.update(ty + "." + method for method in methods)
    return covered


def report(compiler=None, package=None):
    paths = read(INVENTORY)["packages"]
    plan = read(ORDER)
    queue = order(plan, paths)
    package = package or plan["active"]
    require(package in paths, "unknown package")
    step = next(g["step"] for g in plan["steps"] if package in g["packages"])
    result = dict(tag=TAG, package=package, step=step, ordinal=queue.index(package) + 1,
                  packages=len(queue), available=None, covered=None, total=None)
    probe = PROBES / (package + ".gown")
    meta = INVENTORY.parent / "api" / (package + ".json")
    if compiler:
        catalog = subprocess.check_output([compiler, "list", "std"], text=True, timeout=60).splitlines()
        require(catalog == sorted(set(catalog)) and set(catalog) <= paths.keys(), "unexpected catalog")
        result["available"] = len(catalog)
    if not meta.exists() and not probe.exists():
        return result
    groups = read(meta)
    require(set(groups) == {"callables", "fields", "types", "values"}, "unexpected API groups")
    items = [name for group in groups.values() for name in group]
    require(len(items) == len(set(items)), "duplicate API entry")
    covered = referenced(probe, package)
    unknown = covered.difference(items)
    require(not unknown, f"unknown public names in {package} probe: {sorted(unknown)}")
    if compiler:
        require(package in catalog, "package absent from compiler catalog")
        subprocess.run([compiler, "check", probe], check=True, timeout=90)
    result.update(total=len(items), covered=len(covered), remaining=sorted(set(items) - covered),
                  groups={key: [len(covered.intersection(names)), len(names)] for key, names in groups.items()})
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler", type=Path, help="verify imports and compile the current probe")
    parser.add_argument("--package", help="override the active package")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()
    data = report(args.compiler, args.package)
    if args.json:
        print(json.dumps(data, indent=2))
    else:
        print(f"{TAG} step {data['step']}/14, {data['package']} is {data['ordinal']}/{data['packages']} in work order")
        if data["available"] is not None:
            print(f"Available imports {data['available']}/{data['packages']}")
        if data["total"]:
            mode = "compiler-checked" if args.compiler else "declared"
            print(f"{mode} API references {data['covered']}/{data['total']} "
                  f"({100 * data['covered'] / data['total']:.1f}%)")
        else:
            print("No measured API percentage")
