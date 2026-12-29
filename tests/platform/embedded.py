"""Link a freestanding Gown program and execute it in a Thumb instruction emulator."""
import os
from pathlib import Path
import struct
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
TOOLS = ROOT / "target/embedded-tools"
WORK = ROOT / "target/cortex-m4"
FLASH, RAM = 0x08000000, 0x20000000
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")


def output(*args):
    env = dict(os.environ, ZIG_GLOBAL_CACHE_DIR=str(WORK/"cache"), ZIG_LOCAL_CACHE_DIR=str(WORK/"local"))
    return subprocess.check_output(args, cwd=WORK, env=env, timeout=60)


def load_flash(elf):
    # Read the little-endian ARM ELF32 image directly. Only the linked flash
    # segments may be loaded. The test startup has no data initialization.
    if elf[:6] != b"\x7fELF\x01\x01" or struct.unpack_from("<HH", elf, 16) != (2, 40):
        raise SystemExit("expected an ARM ELF32 executable")
    entry, phoff, shoff = struct.unpack_from("<III", elf, 24)
    phsize, phnum, shsize, shnum = struct.unpack_from("<HHHH", elf, 42)
    flash = bytearray(65536)
    for i in range(phnum):
        kind, pos, addr, _, size, span = struct.unpack_from("<6I", elf, phoff+i*phsize)
        if kind != 1:
            continue
        offset = addr - FLASH
        if not 0 <= offset <= len(flash) - span or size != span:
            raise SystemExit("unexpected program segment")
        flash[offset:offset+size] = elf[pos:pos+size]
    sp, reset = struct.unpack_from("<II", flash)
    if sp != RAM + 8192 or entry != reset or not reset & 1:
        raise SystemExit("bad stack or Thumb reset vector")
    names = set()
    for i in range(shnum):
        section = struct.unpack_from("<10I", elf, shoff + i*shsize)
        if section[1] != 2:
            continue
        strings = struct.unpack_from("<10I", elf, shoff + section[6]*shsize)[4]
        for j in range(section[4], section[4]+section[5], section[9]):
            name, _, _, info, _, index = struct.unpack_from("<IIIBBH", elf, j)
            if not name or info >> 4 == 0:
                continue
            ident = elf[strings+name:].split(b"\0", 1)[0].decode()
            if index == 0:
                raise SystemExit(f"unresolved external symbol {ident}")
            names.add(ident)
    if names != {"Reset_Handler", "add_one", "increment_word", "update"}:
        raise SystemExit(f"unexpected public symbols: {names}")
    return bytes(flash), sp, reset


def emulate(image, arg):
    sys.path.insert(0, str(ROOT / "target/arm-tools"))
    from armulator.armv6.arm_v6 import ArmV6
    from armulator.armv6.memory_controller_hub import MemoryController
    from armulator.armv6.memory_types import RAM as Bank
    from armulator.armv6.enums import InstrSet

    code, stack, start = image
    cpu = ArmV6()
    cpu.take_reset()
    cpu.registers.sctlr.m = 0
    cpu.registers.select_instr_set(InstrSet.THUMB)
    flash, memory = Bank(len(code)), Bank(8192)
    flash.write(0, len(code), code)
    memory.write(0, 8, struct.pack("<q", arg))
    memory.write(16, 12, struct.pack("<III", 17, 23, 31))
    memory.write(32, 24, struct.pack("<qqq", arg, 1, 0))
    cpu.mem.memories = [MemoryController(flash, FLASH, FLASH + len(code)),
                        MemoryController(memory, RAM, RAM + 8192)]
    cpu.registers.set_sp(stack)
    cpu.registers.branch_to(start & ~1)
    for _ in range(256):
        offset = cpu.registers.pc_store_value() - FLASH
        if not 0 <= offset < len(code):
            raise SystemExit(f"execution left the test image at {offset:#x}")
        if code[offset:offset+2] == b"\x00\xbe":
            break
        cpu.emulate_cycle()
    else:
        raise SystemExit("execution never reached the completion breakpoint")
    value = struct.unpack("<q", memory.read(8, 8))[0]
    if value != arg + 1 or cpu.registers.get_sp() != stack or flash.read(0, len(code)) != code:
        raise SystemExit(f"failed for input {arg}, result {value}")
    if memory.read(0, 8) != struct.pack("<q", arg):
        raise SystemExit("shared integer input changed")
    guard, word, end = struct.unpack("<III", memory.read(16, 12))
    if (guard, word, end) != (17, (arg + 1) & 0xffffffff, 31):
        raise SystemExit(f"wrong uint32 output or damaged guards: {guard}, {word}, {end}")
    first, second, result = struct.unpack("<qqq", memory.read(32, 24))
    if (first, second, result) != (arg, 2 * (arg + 1), 2 * (arg + 1)):
        raise SystemExit(f"wrong callback result or struct update: {first}, {second}, {result}")
    return value, word, result


def run():
    zig = TOOLS / "ziglang/zig"
    if not zig.is_file():
        raise SystemExit("Install the optional project-local tools from docs/platform-abi.md")
    WORK.mkdir(parents=True, exist_ok=True)
    flags = [CLANG, "--target=thumbv7em-none-eabi", "-mcpu=cortex-m4", "-mthumb", "-c"]
    for stem in ("core", "callback"):
        ir = output(CLI, "emit-llvm", HERE/f"{stem}.gown", "--lib", "--target", "thumbv7em-none-eabi")
        (WORK/f"{stem}.ll").write_bytes(ir)
        output(*flags, "-O2", "-Wno-override-module", f"{stem}.ll", "-o", f"{stem}.o")
    output(*flags, HERE/"startup.s", "-o", "startup.o")
    output(zig, "ld.lld", "--no-undefined", "-T", HERE/"cortex-m4.ld",
           "-Map=firmware.map", "startup.o", "core.o", "callback.o", "-o", "firmware.elf")
    image = load_flash((WORK/"firmware.elf").read_bytes())
    for arg in (41, -2, 4294967295):
        wide, word, result = emulate(image, arg)
        print(f"Cortex-M4 image, Thumb emulation: {arg} -> {wide}, uint32 {word}, callback {result}")
    print("Linked without system libraries. ELF and map: target/cortex-m4/")


if __name__ == "__main__":
    run()
