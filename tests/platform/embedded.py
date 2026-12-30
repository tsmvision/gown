"""Link a freestanding Gown program and execute it in a Thumb instruction emulator."""
import os
from pathlib import Path
import struct
import subprocess
import sys

import core_calls
import device
import interrupt
import thumb_records
from layout_cases import rejections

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
    expected = {
        "Reset_Handler", "add_one", "increment_word", "update", "transfer",
        "record_irq", "copy_words", "update_signed", "guarded_and", "guarded_or",
        "dispatch_word", "dispatch_index",
        "range_words", "range_signed", "narrow_input", "widen_input",
        "notify", "probe_read", "probe_report", "probe_done", "alter_packet",
        "copy_record", "probe_packet", "probe_local", "probe_words",
        "packet_event", "wide_event", "probe_wide", "probe_combine",
        "five_event", "six_event", "seven_event", "probe_tail",
        "test_flag", "probe_test", "probe_predicate",
        "mix_flags", "flag_value", "probe_compose", "probe_select",
        "mix_wide_flags", "wide_flag_value", "probe_wide_compose", "probe_wide_select",
        "probe_packet_report", "classify", "choose_flag", "probe_flag", "replace_word", "replace_signed",
    }
    expected.update(thumb_records.functions())
    if set(symbols) != expected:
        raise SystemExit(f"missing {expected - symbols.keys()}, unexpected {symbols.keys() - expected}")
    return (bytes(flash), sp, reset), symbols


def check_immediate_decode(opcode, *, has_carry):
    # Armulator 1.1.3 rotates a modified immediate as an eight-bit value.
    # Accept an already correct decode or exactly that older behavior.
    bits = opcode.instruction
    imm12 = ((bits >> 15) & 0x800) | ((bits >> 4) & 0x700) | (bits & 0xff)
    rotation = imm12 >> 7
    if rotation < 8:
        return  # Literal or replicated bytes retain the input carry.
    byte = 0x80 | (imm12 & 0x7f)
    expected = byte << (32 - rotation)
    if opcode.imm32 == expected and (not has_carry or opcode.carry == expected >> 31):
        return
    shift = rotation % 8
    legacy = ((byte >> shift) | (byte << (8 - shift))) & 0xff
    if opcode.imm32 != legacy or (has_carry and opcode.carry != legacy >> 7):
        raise SystemExit(f"unexpected {type(opcode).__name__} decoding for {bits:#x}")
    opcode.imm32 = expected
    if has_carry:
        opcode.carry = expected >> 31


def thumb_cpu(code):
    from armulator.armv6.arm_v6 import ArmV6
    from armulator.armv6.opcodes.concrete.bfi_t1 import BfiT1
    from armulator.armv6.opcodes.concrete.cbz_t1 import CbzT1
    from armulator.armv6.opcodes.concrete.cmp_immediate_t2 import CmpImmediateT2
    from armulator.armv6.opcodes.concrete.mov_immediate_t2 import MovImmediateT2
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
            elif isinstance(opcode, MovImmediateT2):
                check_immediate_decode(opcode, has_carry=True)
            elif isinstance(opcode, CmpImmediateT2):
                check_immediate_decode(opcode, has_carry=False)
            elif isinstance(opcode, BfiT1) and self.condition_passed():
                # Armulator 1.1.3 reads the destination field positions
                # from the source instead of inserting its low bits.
                lo, hi = opcode.lsbit, opcode.msbit
                if not 0 <= lo <= hi < 32:
                    raise SystemExit("unexpected Thumb BFI field")
                mask = (1 << (hi + 1)) - (1 << lo)
                keep = self.registers.get(opcode.d) & ~mask
                source = self.registers.get(opcode.n)
                want = keep | ((source << lo) & mask)
                super().execute_instruction(opcode)
                got = self.registers.get(opcode.d)
                if got != want:
                    if got != (keep | (source & mask)):
                        raise SystemExit(f"unexpected Thumb BFI result {got:#x}")
                    self.registers.set(opcode.d, want)
                return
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


def check_immediates(code):
    # Start immediately after the last branch marker. Check the assembled
    # values and the carry flag without decoding the instruction fields here.
    start = code.index(b"\x02\xbe") + 2
    for carry in (0, 1):
        cpu, _ = thumb_cpu(code)
        cpu.registers.branch_to(FLASH + start)
        for rd, value, flag in ((0, 0x80000000, 1), (1, 0x40000000, 0),
                                (2, 0xa500, 0), (3, 0x1fe, 0),
                                (12, 0x80000000, carry), (4, 0xff00ff00, carry)):
            cpu.registers.cpsr.c = carry
            cpu.emulate_cycle()
            got = cpu.registers.get(rd)
            if got != value or cpu.registers.cpsr.c != flag:
                raise SystemExit(f"Thumb MOV r{rd}: got {got:#x}, C={cpu.registers.cpsr.c}, "
                                 f"expected {value:#x}, C={flag}")
    print("Thumb decoder: twelve MOV immediate and carry checks passed")


def check_insertions(code):
    start = code.index(b"\x03\xbe") + 2
    for source in (0, 1, 2, 3):
        cpu, _ = thumb_cpu(code)
        reg = cpu.registers
        reg.branch_to(FLASH + start)
        reg.set(12, 0xaaaafffd)
        reg.set(1, source)
        reg.set(4, 0xffffc1ff)
        reg.set(3, 0x15)
        reg.set(5, 0x80000001)
        reg.set(2, 0x80000000)
        reg.set(6, 0xbeef1234)
        reg.cpsr.c = source & 1
        for rd, want in ((12, 0xaaaaffff if source & 1 else 0xaaaafffd),
                         (4, 0xffffebff), (5, 1), (6, 0x12341234)):
            cpu.emulate_cycle()
            if reg.get(rd) != want or reg.cpsr.c != (source & 1):
                raise SystemExit(f"Thumb BFI r{rd}: got {reg.get(rd):#x}, expected {want:#x}, "
                                 f"carry {reg.cpsr.c}")
    print("Thumb execution: sixteen bit-field insertions and carry checks passed")


def check_rotations(flags, zig):
    # Let the assembler choose the encoding for each distinct shifted byte.
    # The expected values come directly from the input operands.
    values = [byte << shift for shift in range(1, 25) for byte in range(128, 256)]
    source = ".syntax unified\n.thumb\n.cpu cortex-m4\n.text\n.global moves\n.thumb_func\nmoves:\n"
    source += "".join(f"    movs.w r0, #{v:#x}\n" for v in values)
    source += "".join(f"    cmp.w r1, #{v:#x}\n" for v in values)
    (WORK/"moves.s").write_text(source)
    output(*flags, "moves.s", "-o", "moves.o")
    output(zig, "ld.lld", "--oformat=binary", "-Ttext=0", "--entry=moves",
           "moves.o", "-o", "moves.bin")
    code = (WORK/"moves.bin").read_bytes()
    if len(code) != 8 * len(values):
        raise SystemExit("expected one 32-bit MOV and one 32-bit CMP per operand")
    cpu, _ = thumb_cpu(code)
    cpu.registers.branch_to(FLASH)
    for value in values:
        cpu.emulate_cycle()
        if (cpu.registers.get(0), cpu.registers.cpsr.c) != (value, value >> 31):
            raise SystemExit(f"unexpected Thumb MOV result or carry for {value:#x}")
    # Compare each operand with itself, the preceding word and its sign
    # complement. Derive NZCV from the original operands, not the MOV result.
    for delta in (0, -1, 2**31):
        cpu.registers.branch_to(FLASH + 4 * len(values))
        for value in values:
            lhs = (value + delta) & 0xffffffff
            cpu.registers.set(1, lhs)
            cpu.emulate_cycle()
            flags = cpu.registers.cpsr
            actual = (flags.n, flags.z, flags.c, flags.v)
            result = (lhs - value) & 0xffffffff
            overflow = ((lhs ^ value) & (lhs ^ result)) >> 31
            expected = (result >> 31, int(lhs == value), int(lhs >= value), overflow)
            if actual != expected or cpu.registers.get(1) != lhs:
                raise SystemExit(f"Thumb CMP {lhs:#x}, {value:#x}: NZCV {actual}, expected {expected}")
    print(f"Thumb decoder: {len(values)} MOV and {3*len(values)} CMP rotation cases passed")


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
    modules = ("core", "callback", "device", "arrays", "selection", "conversions", "events", "core_records", "multi", "predicates", "generics")
    for stem in modules:
        ir = output(CLI, "emit-llvm", HERE/f"{stem}.gown", "--lib", "--target", "thumbv7em-none-eabi")
        (WORK/f"{stem}.ll").write_bytes(ir)
    rejections(CLI, WORK/"invalid_layout.gown", "thumbv7em-none-eabi")
    print("Cortex-M4: 12 layout, 6 alias and 6 profile rejections passed")
    thumb_records.generate(WORK)
    (WORK/"layouts.ll").write_bytes(output(CLI, "emit-llvm", "layouts.gown", "--lib",
                                            "--target", "thumbv7em-none-eabi"))
    modules += ("layouts",)
    sys.path.insert(0, str(ROOT / "target/arm-tools"))
    output(*flags, HERE/"branches.s", "-o", "branches.o")
    output(zig, "ld.lld", "--oformat=binary", "-Ttext=0", "--entry=branch_probe",
           "branches.o", "-o", "branches.bin")
    probes = (WORK/"branches.bin").read_bytes()
    check_branches(probes)
    check_immediates(probes)
    check_insertions(probes)
    check_rotations(flags, zig)
    output(*flags, HERE/"startup.s", "-o", "startup.o")
    for level in ("-O0", "-O2"):
        suffix = "-O0" if level == "-O0" else ""
        for stem in modules:
            output(*flags, level, "-Wno-override-module", f"{stem}.ll", "-o", f"{stem}{suffix}.o")
        callers = []
        for source in (HERE/"core_records.c", WORK/"layout_callers.c"):
            caller = f"{source.stem}_caller{suffix}.o"
            output(*flags, level, "-ffreestanding", "-std=c11", "-Wall", "-Wextra", "-Werror",
                   source, "-o", caller)
            callers.append(caller)
        elf = f"firmware{suffix}.elf"
        output(zig, "ld.lld", "--no-undefined", "-T", HERE/"cortex-m4.ld",
               f"-Map=firmware{suffix}.map", "startup.o", *callers, *(f"{s}{suffix}.o" for s in modules),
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
