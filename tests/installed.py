"""Verify a downloaded distribution on a host with no source checkout."""
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import tarfile
import tempfile
import zipfile

DIST = Path(__file__).resolve().parent
WORK = DIST.parent / "Gown installation tests"
EXT = ".exe" if os.name == "nt" else ""
TARGETS = {("Windows", "amd64"): "windows-amd64", ("Linux", "x86_64"): "linux-amd64",
           ("Darwin", "arm64"): "darwin-arm64"}


def assert_test_pass(text, package, *, cases=(), local=False, empty=False):
    """Compare the full transcript, permitting only the measured time to vary."""
    pattern = "".join(re.escape(f"=== RUN   {name}\n{output}--- PASS: {name} (") +
                      r"\d+\.\d{2}s\)\n" for name, output in cases)
    if local or cases:
        pattern += "PASS\n"
    pattern += re.escape(f"ok  \t{package}\t") + r"\d+\.\d{3}s"
    if empty:
        pattern += re.escape(" [no tests to run]")
    assert re.fullmatch(pattern + "\n", text), (package, text)


def check_windows_stack(gown):
    """Read SizeOfStackReserve from the Windows amd64 PE32+ optional header."""
    with Path(gown).open("rb") as image:
        image.seek(0x3C)
        pe = int.from_bytes(image.read(4), "little")
        image.seek(pe)
        assert image.read(4) == b"PE\0\0"
        optional = pe + 24
        image.seek(optional)
        assert image.read(2) == b"\x0b\x02"
        image.seek(optional + 72)
        reserve = int.from_bytes(image.read(8), "little")
        assert reserve >= 8 * 1024 * 1024, (gown, reserve)


def check_cli(gown, version, work):
    """Check the same command contract before packaging and after extraction."""
    if os.name == "nt":
        check_windows_stack(gown)

    def run(*args, status=0):
        r = subprocess.run([gown, *args], cwd=work, capture_output=True, encoding="utf-8",
                           timeout=30, env=dict(os.environ, GOWN_CLANG=str(work / "absent clang")))
        assert r.returncode == status, (args, r)
        assert not (r.stdout if status else r.stderr), (args, r)
        return r.stderr if status else r.stdout

    target = TARGETS[platform.system(), platform.machine().lower()].replace("-", "/")
    assert run("version") == f"gown version {version} {target}\n"
    help_text = run("help")
    assert help_text.startswith("Gown is a tool for managing Gown source code.\n\nUsage:\n\n\tgown <command> [arguments]\n")
    assert run(status=2) == run("-h", status=2) == run("--help", status=2) == help_text
    for flag, spelling in (("-v", "-v"), ("-V", "-V"), ("--version", "-version")):
        error = f"flag provided but not defined: {spelling}\n" + help_text
        assert run(flag, status=2) == run(flag, "extra", status=2) == error
    names = ["build", "check", "doc", "emit-header", "emit-llvm", "fmt", "list", "run", "test", "version"]
    for name in names:
        assert f"\t{name:<11} " in help_text
        usage = run("help", name).splitlines()[0]
        assert usage.startswith("usage: gown " + name)
        extra = " and 'gown help testflag'" if name == "test" else ""
        assert run(name, "-h", status=2) == f"{usage}\nRun 'gown help {name}'{extra} for details.\n"
    assert "unknown command" in run("bogus", status=2)
    assert "unknown help topic" in run("help", "bogus", status=2)
    assert "usage: gown version" in run("version", "extra", status=2)
    assert "flag needs an argument: -o" in run("build", "-o", status=2)
    assert "flag provided but not defined: -bogus" in run("check", "-bogus", status=2)
    paths = run("list", "std").splitlines()
    assert paths == sorted(set(paths)) and "testing" in paths
    assert "\t-short\n" in run("help", "testflag")
    assert {"encoding/base32", "encoding/binary", "net/http", "slices", "unicode/utf8"} <= set(paths)
    assert "usage: gown list" in run("list", "std", "extra", status=2)
    # Close the reader before starting the command to avoid a race with short output.
    for args in (("list", "std"), ("help",), ("version",)):
        reader, writer = os.pipe()
        os.close(reader)
        try:
            child = subprocess.run([gown, *args], cwd=work, stdout=writer, stderr=subprocess.PIPE, timeout=30)
        finally:
            os.close(writer)
        assert child.returncode == (1 if os.name == "nt" else 141) and not child.stderr, (args, child)
    print("Verified all command help, usage, streams, exit codes and", len(paths), "standard imports")


DEFAULT_LOG = ("api: request=42 true\napi: status 100%\napi: ok 2 false\n"
               "api: 4 5\napi: 9 8\nπ two\nlines\n\n")


def check_standard_library(gown, root, work):
    """Run the same native probe from the checkout and each standalone archive."""
    def run(*args, reject=False, stderr=""):
        result = subprocess.run([gown, *args], cwd=work, capture_output=True, encoding="utf-8", timeout=60)
        assert result.returncode == int(reject), (args, result)
        assert (result.stdout if reject else result.stderr) == stderr, (args, result)
        return result.stderr if reject else result.stdout

    source = root / "examples/stdlib.gown"
    expected = ("1\n7\n5\n65536\n128578\n1114111\n65533\n65533\n38600999\n891568578\n910901175\n"
                "3231342946509354535\nmissing\n64\n7\n128\n9223372036854775808\n18446744073709551614\n"
                "1\n9223372036854775808\n2147483648\n-2\n-3\n-2\n1\n1\nok\n")
    assert run("run", source) == expected
    assert run("run", root / "tests/pass/go-base32.gown") == "illegal base32 data at input byte 8\nok\n"
    assert run("run", root / "tests/pass/go-bits-div.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-checksums.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-encoding.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-varint.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-hex-stream.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-ascii85-stream.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-block-stream.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-heap.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-maphash.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-slice-edits.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-map-iterations.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-slice-consumers.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-part-sequences.gown") == "97\n44\nok\n"
    assert run("run", root / "tests/pass/go-cuts.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-builder.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-special-case.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-cmp-or.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-iter-pull.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-iter-entries.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-error-inspection.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-append-numbers.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-quotes.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-fmt-output.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-flag-numbers.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-logger.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-default-log.gown", stderr=DEFAULT_LOG) == "ok\n"
    assert run("run", root / "tests/pass/go-fs.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-local-path.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-io-writers.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-nop-closer.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-offset.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-discard.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-split-funcs.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-scanner-split.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-scanner-buffer.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-buffered-writer.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-stream-errors.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-buffered-reader.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-reader-windows.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-reader-owned.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-environment.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-embedded.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-embed-dir.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-embed-open.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-fs-glob.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-fs-stat.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-fs-walk.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-expand.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-xml-escape.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-xml-tokens.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-record-slice.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-json-valid.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-json-indent.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-csv-writer.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-csv-reader.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-csv-batch.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-regexp.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-regexp-match.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-regexp-find.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-regexp-captures.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-regexp-replace.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-template-escape.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-jsontext-quote.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-jsontext-value.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-jsontext-canonical.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-tabwriter.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-text-scanner.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-template-parse.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-json-v2.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-gob.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-lzw.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-flate.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-deflate.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-zlib.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-gzip.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-bzip2.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-tar.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-zip.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-zip-writer.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-color.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-image.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-draw.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-ycbcr.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-png.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-pngdecode.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-pngencode.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-gif.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-gifall.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-gifencode.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-jpeg.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-jpegdecode.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-jpegencode.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-timeunits.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-duration.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-timelayout.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-dates.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-locparse.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-timewire.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-ticks.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-timers.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-timecalc.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-parseerror.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-daylight.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-locationdata.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-zonebounds.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-zonefile.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-afterfunc.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-tzdata.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-waitcount.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-locks.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-once.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-oncefunc.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-cond.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-syncmap.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-pool.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-ctxvalue.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-ctxdeadline.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-ctxcause.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-ctxafter.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-atomic.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-atomicvalue.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-atomicptr.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-testing.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-testtb.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-testattr.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-testhelper.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-testexit.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-testformat.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-testcleanup.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-testcontext.gown") == "ok\n"
    assert run("run", root / "tests/pass/go-list-ring.gown") == "11\n22\n0\nok\n"
    assert not run("check", "-diagnostics=json", source)
    assert run("emit-llvm", "-debug", source) == run("emit-llvm", source, "--debug")
    with tempfile.TemporaryDirectory(prefix="standard imports ", dir=work) as tmp:
        folder = Path(tmp)
        probe = folder / "probe.gown"
        sample = folder / "two items.zip"
        with zipfile.ZipFile(sample, mode="w") as z:
            z.writestr("note.txt", b"read me", compress_type=zipfile.ZIP_DEFLATED)
            z.writestr("other.txt", b"second")
        relative = sample.relative_to(work).as_posix()
        probe.write_text('''package main

import (
    "archive/zip"
    "io"
    "io/fs"
)

func main() {
    rc, issue := zip.OpenReader("ARCHIVE")
    if issue != nil { return }
    m, err := rc.Open("note.txt")
    if err != nil || rc.Close() != nil { return }
    _, closed := rc.Open("other.txt")
    if closed != fs.ErrClosed { return }
    p, problem := io.ReadAll(&mut m)
    if problem == nil && m.Close() == nil { println(len(p)) }
}
'''.replace("ARCHIVE", relative), encoding="utf-8")
        assert run("run", probe) == "7\n"
        # A data-only import must survive optimization in the standalone executable.
        zones = (root / "src/time/tzdata/zoneinfo.zip").read_bytes()
        for index, directive in enumerate(("", 'import _ "time/tzdata"')):
            probe.write_text(f'package main\n{directive}\nfunc main() {{ println(7) }}\n', encoding="utf-8")
            binary = folder / (f"zones-{index}" + EXT)
            assert not run("build", "-o", binary, probe)
            assert binary.read_bytes().count(zones) == index
            assert subprocess.check_output([binary], cwd=work, text=True, timeout=30) == "7\n"
        packages = run("list", "std").splitlines()
        assert {"embed", "time/tzdata", "math", "math/bits", "io/fs", "io/ioutil", "iter", "log", "sort", "hash/crc32", "hash/crc64",
                "image", "image/color", "image/color/palette", "image/draw", "image/gif", "image/jpeg", "image/png", "archive/tar", "archive/zip", "compress/bzip2", "compress/flate", "compress/gzip", "compress/lzw", "compress/zlib", "encoding", "encoding/csv", "encoding/gob", "encoding/xml", "encoding/json/jsontext", "encoding/json/v2", "html/template", "text/scanner", "text/tabwriter", "text/template", "text/template/parse", "regexp", "regexp/syntax", "hash", "hash/adler32", "hash/fnv", "hash/maphash", "container/heap", "container/list", "container/ring", "unicode/utf16"} <= set(packages)
        for path in packages:
            probe.write_text(f'package main\nimport "{path}"\nfunc main() {{}}\n')
            assert not run("check", probe)
        assert "E101" in run("check", "-package", f"sort={probe}", source, reject=True)
        bad = root / "tests/fail/stdlib-borrow.gown"
        exe = folder / ("program" + EXT)
        for cmd in ("check", "emit-llvm", "build"):
            flags = ["-o", exe] if cmd == "build" else []
            assert "E201" in run(cmd, *flags, bad, reject=True)
            assert not exe.exists()
        assert not run("build", "-o", exe, source)
        assert subprocess.check_output([exe], cwd=work, text=True, timeout=30) == expected
    print("Native standard imports, alias, flag order, shadowing and E201 passed")


def checked_extract(archive, expected, prefix):
    if hashlib.sha256(archive.read_bytes()).hexdigest() != expected:
        raise ValueError("checksum mismatch before installation")
    return extract(archive, prefix)


def extract(archive, prefix):
    prefix.mkdir()
    with tarfile.open(archive, "r:gz") as reader:
        for member in reader:
            dest = prefix / member.name
            if not dest.resolve().is_relative_to(prefix.resolve()):
                raise ValueError(member.name)
            if member.isdir():
                dest.mkdir(parents=True, exist_ok=True)
                continue
            if not member.isfile():
                raise ValueError(member.name)
            dest.parent.mkdir(parents=True, exist_ok=True)
            with reader.extractfile(member) as src, dest.open("xb") as out:
                shutil.copyfileobj(src, out)
            dest.chmod(member.mode & 0o755)
    return prefix / archive.name[:-7]


def call(*args, reject=False, **settings):
    result = subprocess.run(args, cwd=WORK, capture_output=True, encoding="utf-8", timeout=90,
                            env=dict(os.environ, **settings))
    if result.returncode != int(reject):
        raise AssertionError((args, result.returncode, result.stdout, result.stderr))
    return result


def cli(path):
    return path / "bin" / ("gown" + EXT)


def check_transfer_failure(stable, root, case):
    """The published sender loses ownership at the send, before the next read."""
    assert case["revision"] == "ca03753518510f85020ad01f94372dd147bbca83"
    source = root / "channel-moved.gown"
    body = (stable / "tests/fail" / source.name).read_bytes().replace(b"\r\n", b"\n")
    assert hashlib.sha256(body).hexdigest() == case["rejected"][source.name]
    source.write_bytes(body)
    output = root / ("rejected-transfer" + EXT)
    first = None
    for action in ("check", "emit-llvm", "build", "run"):
        args = ("-o", output) if action == "build" else ()
        result = call(cli(stable), action, source, "--diagnostics", "json", *args,
                      reject=True, GOWN_CLANG=str(root / "absent clang"))
        assert not result.stdout and not output.exists()
        issue = json.loads(result.stderr)
        assert issue["code"] == "E204" and "data" in issue["message"], issue
        assert issue["span"] == {"file": str(source), "line": 7, "column": 10}, issue
        move = issue["related"][0]["span"]
        assert move["file"] == str(source) and move["line"] == 6 and issue["help"], issue
        if first is not None:
            assert issue == first, (action, issue, first)
        first = issue
    print("v1.0.0 channel transfer passed. E204 at 7:10 refers to the send on line 6.")


def consumers(stable):
    """Build the historical sources exactly as pinned, normalizing checkout line endings."""
    cases = json.loads((stable / "tests/contracts/consumers.json").read_text(encoding="utf-8"))
    assert set(cases) == {"v0.1.0", "v0.6.0", "v0.17.0", "v0.19.0", "v0.20.0", "v1.0.0"}
    root = WORK / "older projects"
    root.mkdir()
    for tag, case in cases.items():
        assert re.fullmatch("[0-9a-f]{40}", case["revision"])
        for source, digest in case["files"].items():
            body = (stable / "examples" / source).read_bytes().replace(b"\r\n", b"\n")
            assert hashlib.sha256(body).hexdigest() == digest, (tag, source)
            dest = root / source
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(body)
    gown = cli(stable)

    def build(path, expected, *args):
        exe = root / (path.stem + "-program" + EXT)
        call(gown, "build", path, *args, "-o", exe)
        assert call(exe).stdout == expected
        return exe

    build(root / "local/generic.gown", "42\n4294967295\n1\n7\n4294967295\n",
          "--package", "demo/values=" + str(root / "local/values.gown"))
    build(root / "wait-group.gown", "4\n48\n1\n")
    build(root / "channel-transfer.gown", "65\n0\n")
    check_transfer_failure(stable, root, cases["v1.0.0"])
    build(root / "service.gown", "200\ntext/plain\n42\n0\n")
    payload = b'{"profile":{"name":"Jo","id":42},"values":[1,2],"tags":["x"]}'
    (WORK / "input.json").write_bytes(payload)
    convert = build(root / "convert", f"{len(payload)}\n")
    assert (WORK / "output.json").read_bytes() == payload
    (WORK / "input.json").write_bytes(b'{"profile":{"id":0}}')
    assert call(convert).stdout == "decode config: missing JSON field\n1\n$.profile.name\n"
    assert (WORK / "output.json").read_bytes() == payload

    native = root / "native"
    flags = ("--lib", "--allocator", "external")
    for action, suffix in (("emit-header", ".h"), ("emit-llvm", ".ll")):
        (native / ("native" + suffix)).write_text(call(gown, action, native, *flags).stdout, encoding="utf-8")
    exe = native / ("bridge" + EXT)
    call("clang", "-std=c11", "-O2", "-Wno-override-module", native / "caller.c", native / "native.ll", "-o", exe)
    assert call(exe).stdout == "offsets=0,8,16 size=24 amount=42 callbacks=2 allocations=1 releases=1\n"
    print("Consumers: generic library, worker pool, file converter, HTTP, C bridge and channel transfer, 0 source edits")


def check_callers(run, clang, root, work):
    """Run C and C++ against a single checked module and generated header."""
    for opt in ("-O0", "-O2"):
        for suffix, standard, expected in (
                ("c", "c11", "offsets=0,8,16 size=24 amount=42 callbacks=2 allocations=1 releases=1\n"),
                ("cpp", "c++17", "C++17 size=24 signed=64 unsigned=32 callbacks=2 allocations=1 releases=1\n")):
            exe = work / ("caller-" + suffix + opt + EXT)
            obj = exe.with_suffix(".o")
            run(clang, "-std=" + standard, opt, "-Werror", "-I", work, "-c",
                root / ("caller." + suffix), "-o", obj)
            run(clang, opt, "-Wno-override-module", obj, work / "native.ll", "-o", exe)
            got = run(exe).stdout
            assert got == expected, (standard, opt, got)
            print(standard, opt, got.strip())


def check_documents(stable):
    for path in [stable / "INSTALL.md", *(stable / "docs").rglob("*.md")]:
        text = path.read_text(encoding="utf-8")
        prose = re.sub(r"```.*?```|`[^`\n]*`", "", text, flags=re.S)
        for href in re.findall(r"\[[^\]\n]*\]\(([^)]+)\)", prose):
            if not href.startswith(("https://", "http://", "#")):
                target = (path.parent / href.split("#", 1)[0]).resolve()
                assert target.is_relative_to(stable.resolve()) and target.exists(), (path, href)
    for name in ("gown-one-page.md", "gown-one-page.html", "release-notes.md"):
        text = (stable / "docs" / name).read_text(encoding="utf-8")
        assert "In development" not in text and "Development snapshot" not in text, name


def check_shop(stable, gown):
    """Build an offline module at two paths using only the installed archive."""
    roots = [WORK / "shop one", WORK / "another checkout" / "shop"]
    objects = []
    expected = "10\n20\n21\n30\n31\n42\n"
    for root in roots:
        shutil.copytree(stable / "examples/shop", root)
        # A competing unversioned file must never override the exact requirement.
        (root / "vendor/price.gown").write_bytes(b"\xff")
        objects.append(call(gown, "emit-llvm", root).stdout)
        exe = root / ("quote" + EXT)
        call(gown, "build", root, "-o", exe)
        assert call(exe).stdout == expected
        assert_test_pass(call(gown, "test", "-v", root).stdout, "demo/shop",
                         cases=[("TestQuote", "10\n20\n21\n30\n31\n")])
    assert objects[0] == objects[1] and objects[0].count("call void @gown.local.1.init.") == 1
    before = exe.read_bytes()
    absent = root / ("unexpected" + EXT)

    def reject(location, reason):
        errors = []
        for action in ("check", "emit-llvm", "build", "run", "test"):
            flags = ("-o", absent) if action == "build" else ()
            p = call(gown, action, root, *flags, reject=True, GOWN_CLANG=str(WORK / "absent clang"))
            assert not p.stdout and not absent.exists(), p
            assert f"{location}: E101:" in p.stderr and reason in p.stderr, p
            errors.append(p.stderr)
        assert len(set(errors)) == 1, errors
        p = call(gown, "build", root, "-o", exe, reject=True)
        assert p.stderr == errors[0] and not p.stdout
        assert exe.read_bytes() == before and call(exe).stdout == expected

    manifest = root / "gown.mod"
    original = manifest.read_bytes()
    manifest.write_bytes(b"module demo/shop\n")
    reject(f"{root / 'order/cart.gown'}:3:8", "missing exact requirement for 'vendor/price'")
    manifest.write_bytes(original)
    price = root / "vendor/price@v2.3.4/b.gown"
    source = price.read_bytes()
    price.write_bytes(b'package price\nimport "demo/shop/order"\n')
    reject(f"{price}:2:8", "demo/shop/order -> vendor/price -> demo/shop/order")
    price.write_bytes(source)
    assert call(gown, "emit-llvm", root).stdout == objects[0]
    print("Installed shop passed in two paths with one dependency initialization and no failed output")


def verify():
    assert not (DIST.parent / "Cargo.toml").exists()
    WORK.mkdir()
    temp = WORK / "tmp"
    temp.mkdir()
    for name in ("TMPDIR", "TEMP", "TMP"):
        os.environ[name] = str(temp)
    archive, = DIST.glob("gown-*.tar.gz")
    sha = hashlib.sha256(archive.read_bytes()).hexdigest()
    assert Path(str(archive) + ".sha256").read_bytes() == f"{sha}  {archive.name}\n".encode()
    stable = checked_extract(archive, sha, WORK / "installed")
    manifest = json.loads((stable / "manifest.json").read_text(encoding="utf-8"))
    version = manifest["version"]
    source = json.loads((stable / "upstream" / version / "source.json").read_text(encoding="utf-8"))
    assert source["tag"] == version and source["repository"] == "https://github.com/golang/go"
    assert source["items"]["02"] == "src/cmd/go/internal/version/version.go"
    assert (stable / "VERSION").read_bytes() == version.encode("ascii")
    assert (stable / "library/gown.version").read_bytes() == (version + "\n").encode("ascii")
    target = TARGETS[platform.system(), platform.machine().lower()]
    assert manifest["target"] == target and manifest["revision"] == os.environ["GITHUB_SHA"]
    assert stable.name == f"gown-{version}-{target}"
    assert all((stable / file).is_file() for file in (
        "GO-LICENSE", "GO-PATENTS", "GO1-LICENSE", "GO1-PATENTS",
        "src/gown.mod", "src/slices/slices.gown", "src/sort/sort.gown", "docs/install.md",
        "src/encoding/json/jsontext/quote.gown", "src/encoding/json/jsontext/value.gown",
        "src/encoding/json/jsontext/canonical.gown",
        "src/image/geom.gown",
        "src/image/image.gown",
        "src/image/rgba.gown",
        "src/image/gray.gown",
        "src/image/names.gown",
        "src/image/paletted.gown",
        "src/image/ycbcr.gown",
        "src/image/config.gown",
        "src/image/gif/reader.gown",
        "src/image/gif/frame.gown",
        "src/image/gif/animation.gown",
        "src/image/gif/writer.gown",
        "src/image/gif/encode.gown",
        "src/time/tzdata/zoneinfo.zip",
        "src/time/tzdata/README",
        "src/time/bounds.gown",
        "src/time/zonefile.gown",
        "src/time/zoneinfo.gown",
        "src/time/tzset.gown",
        "src/time/tick.gown",
        "src/time/date.gown",
        "src/time/binary.gown",
        "src/time/text.gown",
        "src/time/units.gown",
        "src/time/interval.gown",
        "src/time/parseerror.gown",
        "src/time/fault.gown",
        "src/time/duration.gown",
        "src/image/jpeg/reader.gown",
        "src/image/jpeg/dct.gown",
        "src/image/jpeg/huffman.gown",
        "src/image/jpeg/scan.gown",
        "src/image/jpeg/decode.gown",
        "src/image/jpeg/tables.gown",
        "src/image/jpeg/writer.gown",
        "src/image/png/reader.gown",
        "src/image/png/paeth.gown",
        "src/image/png/decode.gown",
        "src/image/png/writer.gown",
        "src/image/png/palette.gown",
        "src/image/draw/draw.gown",
        "src/image/draw/floyd.gown",
        "src/image/color/color.gown",
        "src/image/color/model.gown",
        "src/image/color/ycbcr.gown",
        "src/image/color/palette.gown",
        "src/image/color/palette/palette.gown",
        "src/archive/tar/common.gown",
        "src/archive/tar/format.gown",
        "src/archive/tar/writer.gown",
        "src/archive/tar/reader.gown",
        "src/archive/zip/zip.gown",
        "src/archive/zip/open.gown",
        "src/archive/zip/struct.gown",
        "src/archive/zip/reader.gown",
        "src/archive/zip/zip64.gown",
        "src/archive/zip/member.gown",
        "src/archive/zip/fields.gown",
        "src/archive/zip/directory.gown",
        "src/archive/zip/writer.gown",
        "src/compress/bzip2/bzip2.gown",
        "src/compress/bzip2/bit_reader.gown",
        "src/compress/bzip2/move_to_front.gown",
        "src/compress/bzip2/huffman.gown",
        "src/compress/bzip2/block.gown",
        "src/compress/bzip2/reader.gown",
        "src/compress/gzip/gunzip.gown",
        "src/compress/gzip/gzip.gown",
        "src/hash/crc32/update.gown",
        "src/compress/zlib/reader.gown",
        "src/compress/zlib/writer.gown",
        "src/hash/adler32/update.gown",
        "src/compress/flate/inflate.gown",
        "src/compress/flate/huffman.gown",
        "src/compress/flate/dict_decoder.gown",
        "src/compress/flate/deflate.gown",
        "src/compress/flate/huffman_code.gown",
        "src/compress/flate/huffman_bit_writer.gown",
        "src/compress/lzw/lzw.gown",
        "src/compress/lzw/reader.gown",
        "src/compress/lzw/writer.gown",
        "src/encoding/gob/encode.gown",
        "src/encoding/gob/decode.gown",
        "src/encoding/json/v2/arshal.gown",
        "src/text/scanner/scanner.gown",
        "src/text/tabwriter/tabwriter.gown",
        "src/html/template/escape.gown", "src/text/template/funcs.gown",
        "src/text/template/parse/node.gown", "src/text/template/parse/lex.gown",
        "src/regexp/regexp.gown", "src/regexp/syntax/prog.gown",
        "src/unicode/utf16/utf16.gown", "src/math/math.gown", "upstream/" + version + "/stdlib.json",
        "compiler/gownc/src/llvm/scheduler/runtime.c", "compiler/gownc/src/llvm/net.c"))
    manual = stable / "docs/gown-one-page.html"
    page = manual.read_text(encoding="utf-8")
    assert f'<span class="version">{version}</span>' in page
    for href in re.findall(r'href="([^"#]+)', page):
        if not href.startswith(("https:", "http:")):
            assert (manual.parent / href).exists(), href
    check_documents(stable)
    assert not list(stable.rglob("*.py"))
    gown = cli(stable)
    check_cli(gown, version, WORK)
    check_standard_library(gown, stable, WORK)
    assert call(gown, "run", stable / "tests/pass/raw-offset.gown").stdout == "42\n2\n40\n"
    failure = call(gown, "check", stable / "tests/fail/raw-escape.gown", reject=True)
    assert not failure.stdout and "raw-escape.gown:6:" in failure.stderr and "E205" in failure.stderr
    app = WORK / "my app"
    app.mkdir()
    main = app / "main.gown"
    main.write_bytes(b'package main\nfunc   main(){println(answer())}\nfunc answer() int{return 42}\n')
    (app / "answer_test.gown").write_bytes(b'package main\nimport "testing"\n'
                                          b'func TestAnswer(t &mut testing.T){t.Check(answer()==42)}\n')
    earlier = WORK / "gown-0.21.0" / "bin" / ("gown" + EXT)
    earlier.parent.mkdir(parents=True)
    shutil.copyfile(DIST / ("baseline" + EXT), earlier)
    earlier.chmod(0o755)
    assert call(earlier, "--version").stdout.strip() == "gown 0.21.0"
    assert call(earlier, "run", app).stdout == "42\n"
    call(gown, "fmt", app, "--check", reject=True)
    call(gown, "fmt", app)
    call(gown, "fmt", app, "--check")
    assert_test_pass(call(gown, "test", app).stdout, app.name)
    exe = WORK / ("answer" + EXT)
    call(gown, "build", app, "-o", exe)
    assert call(exe).stdout == "42\n"
    native = stable / "examples/native"
    for action, suffix in (("emit-header", "h"), ("emit-llvm", "ll")):
        result = call(gown, action, native, "--lib", "--allocator", "external")
        (WORK / ("native." + suffix)).write_text(result.stdout, encoding="utf-8")
    check_callers(call, "clang", native, WORK)
    check_shop(stable, gown)
    consumers(stable)
    print("Verified archive", archive.name, sha, manifest["revision"])

    # A rejected candidate never reaches extraction or replaces the earlier version.
    corrupt = WORK / archive.name
    corrupt.write_bytes(archive.read_bytes()[:-20])
    try:
        checked_extract(corrupt, sha, WORK / "broken upgrade")
    except ValueError as problem:
        assert "checksum" in str(problem)
    else:
        raise AssertionError("truncated upgrade was accepted")
    assert not (WORK / "broken upgrade").exists() and call(exe).stdout == "42\n"
    other = checked_extract(archive, sha, WORK / "upgrade candidate")
    assert call(cli(other), "run", app).stdout == "42\n"
    bad = WORK / ("must not exist" + EXT)
    args = ("build", app, "-o", bad)
    result = call(cli(other), *args, reject=True, GOWN_CLANG=str(WORK / "absent clang"))
    assert "GOWN_CLANG" in result.stderr and not bad.exists()
    unresolved = WORK / "missing symbol.gown"
    unresolved.write_bytes(b'package main\nextern "C" { func missing_test_symbol_71() int }\n'
                           b'func main() { println(missing_test_symbol_71()) }\n')
    call(cli(other), "check", unresolved)
    result = call(cli(other), "build", unresolved, "-o", bad, reject=True)
    assert "missing_test_symbol_71" in result.stdout + result.stderr and "native linker" in result.stderr
    assert not bad.exists()
    stamp = other / "library/gown.version"
    for wrong in ("0.0.1", "go1.0.1", version[2:], "v" + version[2:], version + ".0", version + " "):
        stamp.write_bytes((wrong + "\n").encode("ascii"))
        result = call(cli(other), *args, reject=True)
        assert "incompatible package set" in result.stderr and "matching archive" in result.stderr
        assert not bad.exists()
    stamp.unlink()
    assert "complete gown" in call(cli(other), *args, reject=True).stderr and not bad.exists()
    assert call(gown, "run", app).stdout == call(exe).stdout == "42\n"
    assert call(earlier, "run", app).stdout == "42\n"
    print("Rollback passed: rejected a truncated candidate before extraction")
    print("Installation passed: version, format, test, native output, missing linker, mismatched packages and rollback")


if __name__ == "__main__":
    verify()
