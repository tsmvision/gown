"""Check Gown-generated modules and independent handwritten LLVM probes."""

import os
import sys
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
CLANG = os.environ.get("GOWN_CLANG", "clang")


def check_word_errors(cli, work, env):
    """Library errors must agree before any host linker is available."""
    src = HERE / "word-bridge.gown"
    cases = [(src, "core", "3:8: E302: owned buffers, strings and maps require the alloc or std profile"),
             (src, "alloc", "6:7: E302: importing arbitrary C functions requires std")]
    for line, col, method, part in (
        (12, 33, "LittleEndian.PutUint32", "destination"),
        (13, 38, "BigEndian.Uint32", "input"),
        (16, 29, "BigEndian.PutUint32", "destination"),
        (17, 40, "LittleEndian.Uint32", "input"),
    ):
        short = work / f"short-{line}.gown"
        lines = src.read_text().splitlines(keepends=True)
        lines[line - 1] = lines[line - 1].replace("packet[offset:]", "packet[1:4]")
        short.write_text("".join(lines))
        cases.append((short, "std", f"{line}:{col}: E104: binary.{method} requires 4 bytes, "
                      f"{part} has at most 3"))
    for path, profile, error in cases:
        previous = None
        for action in ("check", "emit-llvm"):
            result = subprocess.run([cli, action, path, "--lib", "--profile", profile],
                                    cwd=work, env=dict(env, GOWN_CLANG=str(work / "no-clang")),
                                    capture_output=True, text=True, timeout=10)
            if (result.returncode != 1 or result.stdout or
                    not result.stderr.startswith(f"{path}:{error}\n") or
                    (previous is not None and previous != result.stderr)):
                raise SystemExit(f"{action} expected {error} for {path}, got {result}")
            previous = result.stderr


def word_module(path):
    ir = path.read_text()
    if re.search(r"@(malloc|calloc|realloc|free)\b", ir):
        raise SystemExit("unexpected system allocator in word bridge")
    for symbol in ("define i32 @exchange_word(", "declare i32 @host_word(",
                   "call ptr @gown_alloc_zeroed(", "call void @gown_release("):
        if symbol not in ir:
            raise SystemExit(f"missing word bridge operation: {symbol}")
    probe = path.with_name("checked-word-bridge.ll")
    probe.write_text(ir.replace("@llvm.trap()", "@word_failed()"))
    return probe


def main():
    cli = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "target/debug/gown").resolve()
    clang_path = shutil.which(CLANG)
    if not clang_path:
        raise SystemExit(f"Clang not found: {CLANG}")
    clang = Path(clang_path).absolute()
    tmp = ROOT / "target/tmp"
    tmp.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=tmp, prefix="platform-") as directory:
        work = Path(directory)
        env = dict(os.environ, TMPDIR=directory, TMP=directory, TEMP=directory)

        def run(*args):
            subprocess.run(args, cwd=work, check=True, timeout=45, env=env)

        def emit(stem, *flags):
            src = HERE / (stem + ".gown")
            run(cli, "check", src, "--lib", *flags)
            ir = subprocess.check_output([cli, "emit-llvm", src, "--lib", *flags],
                                         cwd=work, env=env, text=True, timeout=30)
            path = work / (stem + ".ll")
            path.write_text(ir, encoding="utf-8")
            return path

        run(clang, "--version")
        arrays = emit("arrays", "--profile", "core")
        imported_arrays = emit("import-arrays")
        bridge = emit("bridge")
        check_word_errors(cli, work, env)
        words = emit("word-bridge", "--profile", "std", "--allocator", "external")
        word_guard = word_module(words)
        layout = emit("layout")
        imported = emit("imported", "--package", f"test/pairs={HERE / 'pairs.gown'}")
        mixed = emit("mixed")
        # Test-only LLVM probes use the exact record types emitted by Gown.
        # The C harness supplies real arrays and checks the returned addresses.
        with mixed.open("a", encoding="utf-8") as module:
            for i, name in enumerate(("packet", "words")):
                module.write(f"""
define ptr @next_{name}(ptr %base) {{
  %next = getelementptr %record.{i}, ptr %base, i32 1
  ret ptr %next
}}
""")
        callback = emit("callback")
        callbacks = emit("callbacks")
        events = emit("events", "--profile", "core")
        multi = emit("multi", "--profile", "core")
        generics = emit("generics", "--profile", "core")
        predicates = emit("predicates", "--profile", "core")
        device = emit("device", "--profile", "core")
        conversions = emit("conversions", "--profile", "core")
        division = emit("division", "--profile", "core")
        # Replace only the trap target so a rejected runtime value has an
        # observable exit code without signalling or writing a core dump.
        div_guard = work / "checked-division.ll"
        div_guard.write_text(division.read_text().replace("@llvm.trap()", "@division_failed()"))
        guarded = work / "guarded.ll"
        guarded.write_text(conversions.read_text().replace("@llvm.trap()", "@conversion_failed()"))
        selection = emit("selection", "--profile", "core")
        selected = work / "selected.ll"
        selected.write_text(selection.read_text().replace("@llvm.trap()", "@dispatch_failed()"))
        core = emit("core", "--target", "thumbv7em-none-eabi")
        if re.search(r"@(printf|puts|malloc|calloc|realloc|free)\b", core.read_text()):
            raise SystemExit("unexpected dependency in core module")
        for level in ("-O0", "-O2"):
            exe = work / f"words{level}"
            flags = [clang, level, "-std=c11", "-Wno-override-module", "-Wall", "-Wextra",
                     "-Werror", HERE / "word-bridge.c"]
            run(*flags, words, "-o", exe)
            run(exe)
            run(*flags, word_guard, "-o", exe)
            for offset in ("alloc", 9, 10, 11, 12, 13, -1, -(2**63), 2**63 - 1):
                for little in ("0", "1"):
                    check = subprocess.run([exe, str(offset), little], cwd=work, env=env, timeout=10)
                    if check.returncode != 77:
                        raise SystemExit(f"missing word trap for {offset}, little={little} at {level}")
            print(f"host {level}: 18576 word exchanges and releases, 18 guarded failures passed", flush=True)
            exe = work / f"division{level}"
            run(clang, level, "-std=c11", "-Wno-override-module", HERE / "division.c", div_guard, "-o", exe)
            run(exe)
            for case in "abcd":
                check = subprocess.run([exe, case], cwd=work, env=env, timeout=10)
                if check.returncode != 77:
                    raise SystemExit(f"missing zero-divisor trap in case {case} at {level}")
            print(f"host {level}: 212 quotient and remainder pairs and four zero-divisor traps passed", flush=True)
            exe = work / f"convert{level}"
            run(clang, level, "-std=c11", "-Wno-override-module", HERE / "conversions.c", guarded, "-o", exe)
            for value in (0, 1, 2**31 - 1, 2**31, 2**32 - 1, -1, 2**32, -(2**63), 2**63 - 1):
                check = subprocess.run([exe, str(value)], cwd=work, env=env, timeout=10)
                if check.returncode != (0 if 0 <= value < 2**32 else 77):
                    raise SystemExit(f"unexpected conversion result for {value} at {level}")
            print(f"host {level}: five integer round trips and four guarded failures passed", flush=True)
            exe = work / f"device{level}"
            run(clang, level, "-Wno-override-module", HERE / "device.c", device, "-o", exe)
            run(exe)
            print(f"host {level}: six device transfers and wrapping event counters passed", flush=True)
            exe = work / f"selection{level}"
            run(clang, level, "-std=c11", "-Wno-override-module", HERE / "selection.c", selected, "-o", exe)
            run(exe)
            for value in (-(2**63), -2, 2, 2**63 - 1):
                check = subprocess.run([exe, str(value)], cwd=work, env=env, timeout=10)
                if check.returncode != 77:
                    raise SystemExit(f"missing default-clause trap for {value} at {level}")
            print(f"host {level}: nine switch results and four default-clause traps passed", flush=True)
            exe = work / f"arrays{level}"
            run(clang, level, "-std=c11", "-Wno-override-module", HERE / "arrays.c",
                arrays, imported_arrays, "-o", exe)
            run(exe)
            print(f"host {level}: C and Gown array pointers, alignment and neighbors passed", flush=True)
            exe = work / f"bridge{level}"
            run(clang, level, "-Wno-override-module", HERE / "bridge.c", bridge, "-o", exe)
            run(exe)
            print(f"host {level}: C -> Gown -> C, int64, 32 Boolean cases, void and borrowed integer pointers passed", flush=True)
            for record in (layout, imported):
                exe = work / f"{record.stem}{level}"
                run(clang, level, "-std=c11", "-Wno-override-module", HERE / "layout.c", record, "-o", exe)
                run(exe)
            print(f"host {level}: local and imported @repr(C) offsets, stride and pointer updates passed", flush=True)
            exe = work / f"mixed{level}"
            run(clang, level, "-std=c11", "-Wno-override-module", HERE / "mixed.c", mixed, "-o", exe)
            run(exe)
            print(f"host {level}: mixed integer padding, 24/12-byte strides and four-byte record borrows passed", flush=True)
            for name, module in (("Gown", callback), ("handwritten IR", HERE / "host.ll")):
                exe = work / f"host-{name}{level}"
                run(clang, level, "-Wno-override-module", HERE / "host.c", module, "-o", exe)
                run(exe)
                print(f"host {level}: C -> {name} -> C callback and struct update passed", flush=True)
            exe = work / f"generics{level}"
            run(clang, level, "-Wno-override-module", "-std=c11", "-Wall", "-Wextra", "-Werror",
                HERE / "generics.c", generics, "-o", exe)
            run(exe)
            print(f"host {level}: 75 generic scalar updates and skips passed", flush=True)
            exe = work / f"callbacks{level}"
            run(clang, level, "-Wno-override-module", HERE / "callbacks.c", callbacks, events, multi, predicates, "-o", exe)
            run(exe)
            print(f"host {level}: Gown callbacks with 0–4 and 8 inputs, 180 mixed Boolean callback calls, internal and C predicates, optional results and ordered events passed", flush=True)

        flags = [clang, "--target=thumbv7em-none-eabi", "-mcpu=cortex-m4", "-mthumb",
                 "-O2", "-Wno-override-module", HERE / "thumb.ll"]
        run(*flags, "-c", "-o", "thumb.o")
        run(*flags, "-S", "-o", "thumb.s")
        header = (work / "thumb.o").read_bytes()[:20]
        if header[:6] != b"\x7fELF\x01\x01" or header[16:20] != b"\x01\x00\x28\x00":
            raise SystemExit("expected a 32-bit little-endian ARM ELF relocatable object")
        asm = (work / "thumb.s").read_text(encoding="utf-8")
        write = re.search(r"^write_register:.*?(?=^\.Lfunc_end|^\s*\.size)", asm, re.M | re.S)
        if not write or not re.search(r"^\s*str(?:\.w)?\s", write.group(), re.M):
            raise SystemExit("missing Thumb store instruction in write_register")
        helper = "__aeabi_uldivmod" if "__aeabi_uldivmod" in asm else "not observed"
        print(f"Cortex-M4: ARM object and store passed, division helper: {helper}")
        thumb_events = emit("events", "--target", "thumbv7em-none-eabi")
        run(*flags[:-1], thumb_events, "-c", "-o", "events.o")
        if (work / "events.o").read_bytes()[:20] != header:
            raise SystemExit("invalid ARM event callback object")
        thumb_multi = emit("multi", "--target", "thumbv7em-none-eabi")
        for level in ("-O0", "-O2"):
            obj = work / f"multi{level}.o"
            run(*flags[:4], level, "-Wno-override-module", thumb_multi, "-c", "-o", obj)
            if obj.read_bytes()[:20] != header:
                raise SystemExit(f"invalid ARM multi-input callback object at {level}")
        print("Cortex-M4: callbacks with three through eight inputs compiled at O0 and O2")
        thumb_arrays = emit("arrays", "--target", "thumbv7em-none-eabi")
        for level in ("-O0", "-O2"):
            obj = work / f"arrays{level}.o"
            run(*flags[:4], level, "-Wno-override-module", thumb_arrays, "-c", "-o", obj)
            if obj.read_bytes()[:20] != header:
                raise SystemExit(f"invalid ARM array object at {level}")
        print("Cortex-M4: fixed array exports compiled at O0 and O2")
        division = emit("division", "--target", "thumbv7em-none-eabi")
        run(*flags[:-1], division, "-S", "-o", "division.s")
        arithmetic = (work / "division.s").read_text()
        helper = "__aeabi_ldivmod" if "__aeabi_ldivmod" in arithmetic else "not observed"
        print(f"Gown Cortex-M4: signed 64-bit division helper: {helper}", flush=True)
        thumb_conversions = emit("conversions", "--target", "thumbv7em-none-eabi")
        run(*flags[:-1], thumb_conversions, "-c", "-o", "conversions.o")
        run(*flags[:-1], core, "-c", "-o", "core.o")
        run(*flags[:-1], core, "-S", "-o", "core.s")
        code = (work / "core.s").read_text()
        if (work / "core.o").read_bytes()[:20] != header or not all(name in code for name in ("add_one:", "increment_word:")):
            raise SystemExit("invalid Gown ARM object or missing export")
        if re.search(r"^\s*(?:blx?|b\.w)\s+[A-Za-z_]", code, re.M):
            raise SystemExit("unexpected external call in core exports")
        print("Gown Cortex-M4: core object and both exports passed. No board execution.")


if __name__ == "__main__":
    main()
