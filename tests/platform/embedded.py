"""Link a freestanding Gown program and execute it in a Thumb instruction emulator."""
import os
from pathlib import Path
import struct
import subprocess
import sys

import core_calls
import device
import interrupt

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
    symbols = {}
    for i in range(shnum):
        section = struct.unpack_from("<10I", elf, shoff + i*shsize)
        if section[1] != 2:
            continue
        strings = struct.unpack_from("<10I", elf, shoff + section[6]*shsize)[4]
        for j in range(section[4], section[4]+section[5], section[9]):
            name, address, _, info, _, index = struct.unpack_from("<IIIBBH", elf, j)
            if not name or info >> 4 == 0:
                continue
            ident = elf[strings+name:].split(b"\0", 1)[0].decode()
            if index == 0:
                raise SystemExit(f"unresolved external symbol {ident}")
            if not address & 1 or not FLASH <= (address & ~1) < FLASH + len(flash):
                raise SystemExit(f"invalid Thumb entry for {ident}")
            symbols[ident] = address
    if set(symbols) != {"Reset_Handler", "add_one", "increment_word", "update", "transfer",
                        "record_irq", "copy_words", "update_signed", "guarded_and", "guarded_or",
                        "narrow_input", "widen_input",
                        "notify", "probe_read", "probe_report", "probe_done", "alter_packet",
                        "copy_record", "probe_packet", "probe_local", "probe_words",
                        "packet_event", "wide_event", "probe_combine", "probe_packet_report", "classify"}:
        raise SystemExit(f"unexpected public symbols: {symbols}")
    return (bytes(flash), sp, reset), symbols


def thumb_cpu(code):
    from armulator.armv6.arm_v6 import ArmV6
    from armulator.armv6.opcodes.concrete.cbz_t1 import CbzT1
    from armulator.armv6.memory_controller_hub import MemoryController
    from armulator.armv6.memory_types import RAM as Bank
    from armulator.armv6.enums import InstrSet

    class Thumb(ArmV6):
        def execute_instruction(self, opcode):
            # Armulator 1.1.3 shifts the CBZ/CBNZ halfword displacement
            # by two. Correct this specific decoder issue before execution.
            if isinstance(opcode, CbzT1):
                bits = opcode.instruction
                displacement = (((bits >> 9) & 1) << 6) | (((bits >> 3) & 31) << 1)
                if opcode.imm32 != displacement:
                    if opcode.imm32 != 2 * displacement:
                        raise SystemExit("unexpected CBZ/CBNZ decoder behavior")
                    opcode.imm32 = displacement
            super().execute_instruction(opcode)

    cpu = Thumb()
    cpu.take_reset()
    cpu.registers.sctlr.m = 0
    cpu.registers.select_instr_set(InstrSet.THUMB)
    flash = Bank(len(code))
    flash.write(0, len(code), code)
    cpu.mem.memories = [MemoryController(flash, FLASH, FLASH + len(code))]
    return cpu, flash


def check_branches(code):
    # Locate the targets by their assembled breakpoint markers, independently
    # of the instruction decoder. Exercise both outcomes and both offset widths.
    near, far = code.index(b"\x01\xbe"), code.index(b"\x02\xbe")
    for offset, register, taken, target in [(0, 0, 0, near), (near + 2, 1, 1, far)]:
        for value in (0, 1):
            cpu, _ = thumb_cpu(code)
            cpu.registers.set(register, value)
            cpu.registers.branch_to(FLASH + offset)
            cpu.emulate_cycle()
            expected = target if value == taken else offset + 2
            if cpu.registers.pc_store_value() != FLASH + expected:
                raise SystemExit(f"wrong Thumb branch at {offset}, register value {value}")
    print("Thumb decoder: CBZ and CBNZ taken and fallthrough checks passed")


def emulate(image, arg, case, deliver=False):
    from armulator.armv6.memory_controller_hub import MemoryController
    from armulator.armv6.memory_types import RAM as Bank

    code, stack, start = image
    cpu, flash = thumb_cpu(code)
    memory = Bank(8192)
    memory.write(0, 8, struct.pack("<q", arg))
    memory.write(16, 12, struct.pack("<III", 17, 23, 31))
    memory.write(32, 24, struct.pack("<qqq", arg, 1, 0))
    port = device.Device(case)
    handler = interrupt.vector(code, FLASH)
    interrupt.initialize(memory)
    memory.write(64, 16, struct.pack("<IIII", port.limit, 77, 88, 99))
    cpu.mem.memories.extend([
        MemoryController(port, device.BASE, device.BASE + 16),
        MemoryController(memory, RAM, RAM + 8192),
    ])
    cpu.registers.set_sp(stack)
    cpu.registers.branch_to(start & ~1)
    for _ in range(256):
        offset = cpu.registers.pc_store_value() - FLASH
        if not 0 <= offset < len(code):
            raise SystemExit(f"execution left the test image at {offset:#x}")
        if code[offset:offset+2] == b"\x00\xbe":
            break
        position = port.position
        cpu.emulate_cycle()
        if deliver and port.position != position:
            interrupt.inject(cpu, memory, RAM, handler, port.position)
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
    limit, count, status, guard = struct.unpack("<IIII", memory.read(64, 16))
    if limit != port.limit or guard != 99:
        raise SystemExit(f"{case}: transfer modified adjacent memory")
    port.verify(count, status)
    interrupt.verify(memory, len(port.events) if deliver else 0)
    return value, word, result


def run():
    zig = TOOLS / "ziglang/zig"
    if not zig.is_file():
        raise SystemExit("Install the optional project-local tools from docs/platform-abi.md")
    WORK.mkdir(parents=True, exist_ok=True)
    flags = [CLANG, "--target=thumbv7em-none-eabi", "-mcpu=cortex-m4", "-mthumb", "-c"]
    modules = ("core", "callback", "device", "arrays", "conversions", "events", "core_records", "multi", "predicates")
    for stem in modules:
        ir = output(CLI, "emit-llvm", HERE/f"{stem}.gown", "--lib", "--target", "thumbv7em-none-eabi")
        (WORK/f"{stem}.ll").write_bytes(ir)
    sys.path.insert(0, str(ROOT / "target/arm-tools"))
    output(*flags, HERE/"branches.s", "-o", "branches.o")
    output(zig, "ld.lld", "--oformat=binary", "-Ttext=0", "--entry=branch_probe",
           "branches.o", "-o", "branches.bin")
    check_branches((WORK/"branches.bin").read_bytes())
    output(*flags, HERE/"startup.s", "-o", "startup.o")
    for level in ("-O0", "-O2"):
        suffix = "-O0" if level == "-O0" else ""
        for stem in modules:
            output(*flags, level, "-Wno-override-module", f"{stem}.ll", "-o", f"{stem}{suffix}.o")
        caller = f"record_caller{suffix}.o"
        output(*flags, level, "-ffreestanding", "-std=c11", "-Wall", "-Wextra", "-Werror",
               HERE/"core_records.c", "-o", caller)
        elf = f"firmware{suffix}.elf"
        output(zig, "ld.lld", "--no-undefined", "-T", HERE/"cortex-m4.ld",
               f"-Map=firmware{suffix}.map", "startup.o", caller, *(f"{s}{suffix}.o" for s in modules),
               "-o", elf)
        image, symbols = load_flash((WORK/elf).read_bytes())
        core_calls.run(level, image, symbols, thumb_cpu, FLASH, RAM)
        for i, case in enumerate(device.CASES):
            arg = (41, -2, 4294967295)[i % 3]
            wide, word, result = emulate(image, arg, case)
            interrupted = emulate(image, arg, case, deliver=True)
            if interrupted != (wide, word, result):
                raise SystemExit(f"{case}: event delivery changed the result")
            print(f"Cortex-M4 {level}, Thumb emulation: {arg} -> {wide}, uint32 {word}, "
                  f"callback {result}, device {case} passed with {len(device.CASES[case][3])} synthetic events")
    print("Linked without system libraries. ELF and map: target/cortex-m4/")


if __name__ == "__main__":
    run()
