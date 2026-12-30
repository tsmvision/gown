"""Record declarations shared by the host and freestanding layout tests."""
from itertools import product
import subprocess

LAYOUTS = [ts for count in range(1, 7) for ts in product(("uint32", "int64"), repeat=count)]


def fields(types):
    return "; ".join(f"v{i} {ty}" for i, ty in enumerate(types))


def reject(cli, target, path, source, location, reason):
    path.write_text(source)
    messages = []
    for action in ("check", "emit-llvm"):
        p = subprocess.run([cli, action, path, "--lib", "--target", target], text=True, capture_output=True, timeout=15)
        if (p.returncode != 1 or p.stdout or not p.stderr.startswith(f"{path}:{location}:")
                or reason not in p.stderr):
            raise SystemExit(f"{action} expected {location} and {reason}\n{source}\n{p.stderr}")
        messages.append(p.stderr)
    if messages[0] != messages[1]:
        raise SystemExit(f"inconsistent diagnostics\n{source}")


def rejections(cli, path, target):
    for count in range(1, 7):
        types = ("int64", "uint32") * 3
        header = f"package layouts\n@repr(C)\ntype Item struct {{ {fields(types[:count])} }}\n"
        reject(cli, target, path, header + 'export "C" func send(a Item) {}\n',
               "4:22: E301", "passed by reference")
        reject(cli, target, path, header.replace("@repr(C)", "") + 'export "C" func send(a &Item) {}\n',
               "4:22: E301", "no C layout guarantee")
        visit = 'extern "C" { func visit(a &mut Item, b &Item) }'
        if target != "host":
            reject(cli, target, path, header + visit, "4:19: E302", "requires std")
            visit = "func visit(a &mut Item, b &Item) {}"
        reject(cli, target, path, header + visit + '''
func send(a &mut Item) {
    visit(a, a)
}
''', "6:5: E201", "overlapping arguments")
