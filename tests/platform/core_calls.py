"""Exercise core exports in linked Thumb images with integer AAPCS arguments."""
import struct

import thumb_records


def run(level, image, symbols, thumb_cpu, flash_base, ram_base):
    from armulator.armv6.memory_controller_hub import MemoryController
    from armulator.armv6.memory_types import RAM as Bank

    code, stack, reset = image
    trap = object()
    callbacks = ("probe_read", "probe_report", "probe_done")
    packet_callbacks = ("probe_combine", "probe_packet_report")
    wide_callbacks = ("probe_wide",)
    mixed = ("probe_compose", "flag_value")
    wide_mixed = ("probe_wide_compose", "wide_flag_value")
    probes = (mixed + wide_mixed + callbacks + packet_callbacks + wide_callbacks
              + ("probe_tail", "probe_test"))
    entries = {symbols[name] & ~1: name for name in probes}

    # Return to the reset address as a sentinel. No startup code runs here.
    def invoke(name, args, inputs, expected, result, stack_arg=0, *, wide=False, calls=()):
        cpu, flash = thumb_cpu(code)
        mem = Bank(8192)
        mem.write(0, len(inputs), inputs)
        mem.write(8184, 8, struct.pack("<q", stack_arg))
        cpu.mem.memories.append(MemoryController(mem, ram_base, ram_base + 8192))
        reg = cpu.registers
        reg.set_sp(stack - 8)
        reg.set_lr(reset)
        for i, value in enumerate(args):
            reg.set(i, value & 0xffffffff)
        for i in range(4, 12):
            reg.set(i, 0x87650000 + i)
        reg.branch_to(symbols[name] & ~1)
        observed = []
        for _ in range(128):
            pc = reg.pc_store_value()
            if pc == reset & ~1:
                trapped = False
                break
            if pc in entries:
                if reg.get_sp() % 8:
                    raise SystemExit(f"{level} {name}: unaligned stack on entry to {entries[pc]}")
                if entries[pc] == "probe_tail":
                    check_arguments(name, reg, mem, *layouts[name])
                elif entries[pc] in mixed:
                    _, first, tag, second = args
                    check_arguments(name, reg, mem, (first, tag, 0xffffffff, 0xfffffffe),
                                    ((0, "I", second),))
                elif entries[pc] in wide_mixed:
                    _, first, tag, second = args
                    # One padding word separates the last flag from the
                    # eight-byte aligned signed value at stack offset 16.
                    check_arguments(name, reg, mem, (first, second, 0xffffffff, 0xfffffffe),
                                    ((0, "I", int(tag < 2**31)), (4, "I", tag),
                                     (8, "I", tag & 1), (16, "q", 8589934595),
                                     (24, "I", 0xffffffff)))
                observed.append(entries[pc])
            offset = pc - flash_base
            if not 0 <= offset <= len(code) - 2:
                raise SystemExit(f"{level} {name}: PC left linked flash")
            # Clang lowers llvm.trap to the 16-bit UDF instruction here.
            if code[offset:offset+2] == b"\xfe\xde":
                trapped = True
                break
            cpu.emulate_cycle()
        else:
            raise SystemExit(f"{level} {name}: no return or trap for {args}")
        if tuple(observed) != calls:
            raise SystemExit(f"{level} {name}: observed callbacks {observed}, expected {calls}")
        if trapped != (result is trap):
            raise SystemExit(f"{level} {name}: unexpected trap state for {args}")
        actual = mem.read(0, len(expected))
        if actual != expected:
            pos = next(i for i, (a, b) in enumerate(zip(actual, expected)) if a != b)
            raise SystemExit(f"{level} {name}: RAM +{pos} for {args}: got {actual[pos]:#04x}, "
                             f"expected {expected[pos]:#04x}")
        if flash.read(0, len(code)) != code:
            raise SystemExit(f"{level} {name}: flash changed for {args}")
        if trapped:
            return
        value = reg.get(0)
        if wide:
            value = struct.unpack("<q", struct.pack("<II", value, reg.get(1)))[0]
        if (result is not None and value != result) or reg.get_sp() != stack - 8:
            raise SystemExit(f"{level} {name}: result {value}, expected {result}, or stack imbalance")
        if calls and mem.read(8184, 8) != struct.pack("<q", stack_arg):
            raise SystemExit(f"{level} {name}: caller stack guard changed")
        if any(reg.get(i) != 0x87650000 + i for i in range(4, 12)):
            raise SystemExit(f"{level} {name}: callee-saved register changed")
        return value

    # Check live inputs at the callback entry before a callee can spill
    # registers. Ignore padding contents, but require the exact offsets of
    # the adjacent arguments. Stack positions below are in bytes.
    layouts = {
        "five_event": ((0xffffffff, 0xfffffffe, 0xffffffff, 0x80000000),
                       ((0, "I", 7), (8, "q", 8589934595))),
        "six_event": ((0xffffffff, 0x80000000, 9, None),
                      ((0, "q", -4294967297), (8, "q", 8589934595), (16, "I", 11))),
        "seven_event": ((0xffffffff, None, 0xffffffff, 0xfffffffe),
                        ((0, "q", 8589934595), (8, "I", 7), (16, "q", -8589934593),
                         (24, "I", 0x80000000), (32, "q", 17179869191))),
    }

    def check_arguments(name, reg, mem, registers, fields):
        for i, expected in enumerate(registers):
            if expected is not None and reg.get(i) != expected:
                raise SystemExit(f"{level} {name}: r{i} expected {expected:#x}, got {reg.get(i):#x}")
        for offset, fmt, expected in fields:
            pos = reg.get_sp() - ram_base + offset
            size = struct.calcsize("<" + fmt)
            if pos < 0 or pos + size > 8184:
                raise SystemExit(f"{level} {name}: argument outside the outgoing stack area")
            value, = struct.unpack("<" + fmt, mem.read(pos, size))
            if value != expected:
                raise SystemExit(f"{level} {name}: sp+{offset} expected {expected}, got {value}")

    thumb_records.run(level, ram_base, invoke)

    for name in layouts:
        for raw in (0, -4294967297, 2**31, -(2**63), 2**63 - 1):
            block = bytearray([0xa5] * 88)
            struct.pack_into("<q", block, 72, raw)
            want = {"five_event": raw & 0xffffffff, "six_event": raw, "seven_event": None}
            invoke(name, (symbols["probe_tail"],), bytes(block), bytes(block), want[name],
                   0x1122334455667788, wide=name == "six_event", calls=("probe_tail",))
    print(f"Cortex-M4 {level}: 15 callbacks with five, six or seven inputs passed")

    # The two [3]uint32 rows begin four bytes past an eight-byte boundary.
    for middle in (41, 0xffffffff):
        before = struct.pack("<9I", 11, 21, middle, 23, 12, 0, 0, 0, 13)
        value = (middle + 1) & 0xffffffff
        after = struct.pack("<9I", 11, 21, middle, 23, 12, 21, value, 23, 13)
        invoke("range_words", (ram_base + 4,), before, before, (44 + middle) & 0xffffffff)
        invoke("copy_words", (ram_base + 4, ram_base + 20), before, after, value)

    for a, b in ((-9, 2**32), (-4294967297, -23), (2**63 - 1, 0)):
        block = struct.pack("<4q", 99, a, b, 100)
        invoke("range_signed", (ram_base + 8,), block, block, a + 2 * b, wide=True)
    print(f"Cortex-M4 {level}: five read-only array range calls passed")

    # r1 is padding. The signed index occupies r2:r3. Delta is on the stack.
    for index in (0, 1, -1, 2, 2**32, -(2**63)):
        row = [11, -4294967297, 4294967295, 12]
        before = struct.pack("<4q", *row)
        delta = -2 if index == 0 else 1
        result = trap
        if 0 <= index < 2:
            row[index + 1] += delta
            result = row[index + 1]
        invoke("update_signed", (ram_base + 8, 77, index, index >> 32),
               before, struct.pack("<4q", *row), result, delta, wide=True)
    print(f"Cortex-M4 {level}: four array updates and four guarded index traps passed")

    for name, skipped in (("guarded_and", 0), ("guarded_or", 1)):
        for index in (-(2**63), -1, 0, 1, 2, 2**32, 2**63 - 1):
            row = [11, -1, 2**32 - 1, 12]
            before = struct.pack("<4q", *row)
            result = skipped
            if 0 <= index < 2:
                row[index + 1] += 1
                result = int(row[index + 1] > 0)
            invoke(name, (ram_base + 8, 77, index, index >> 32), before,
                   struct.pack("<4q", *row), result, wide=True)
    print(f"Cortex-M4 {level}: four conditional writes and ten skipped accesses passed")

    for key in (0, 1, 2**31 - 1, 2**31, 2**32 - 1):
        trace, result = 7, 33
        for digit, test in enumerate((0, 2**32 - 1, 2**31), 1):
            trace = trace * 10 + digit
            if key == test:
                result = 11 if digit < 3 else 22
                break
        before = struct.pack("<4I", 11, 0, 99, 12)
        after = struct.pack("<4I", 11, trace, result, 12)
        invoke("dispatch_word", (ram_base + 4, key), before, after, result)

    for index in (-(2**63), -2, -1, 0, 1, 2, 2**32, 2**63 - 1):
        row = [11, -1, 2**32 - 1, 12]
        before = struct.pack("<4q", *row)
        result = trap
        if index in (-1, 2**32):
            result = index
        elif index in (0, 1):
            row[index + 1] += 1
            result = row[index + 1]
        invoke("dispatch_index", (ram_base + 8, 77, index, index >> 32), before,
               struct.pack("<4q", *row), result, wide=True)
    print(f"Cortex-M4 {level}: nine switch results and four default-clause traps passed")

    guard = struct.pack("<II", 0x98765432, 0x01234567)
    for n in (0, 1, 2**31 - 1, 2**31, 2**32 - 1):
        word = invoke("narrow_input", (n, n >> 32), guard, guard, n)
        # Seed the high result register to catch a missing zero extension.
        invoke("widen_input", (word, 0xdeadbeef), guard, guard, n, wide=True)
    for n in (-1, 2**32, -(2**63), 2**63 - 1):
        invoke("narrow_input", (n, n >> 32), guard, guard, trap)
    print(f"Cortex-M4 {level}: five conversion round trips and four narrowing traps passed")

    # The integer-only C entry calls a Gown Boolean predicate internally.
    # r1 is an unused word between the tag and the aligned signed argument.
    for tag in (0, 2**31 - 1, 2**31, 2**32 - 1):
        for delta in (-(2**63), -(2**32) - 1, -(2**32), 0, 2**32 + 3):
            want = delta if tag >= 2**31 and delta < -(2**32) else 2**32 + 1
            invoke("classify", (tag, 0xdeadbeef, delta, delta >> 32),
                   guard, guard, want, wide=True)
            truth = int(tag >= 2**31 and delta < -(2**32))
            invoke("test_flag", (symbols["probe_test"], tag, delta, delta >> 32),
                   guard, guard, truth, calls=("probe_test",))
            invoke("probe_predicate", (tag, 0xdeadbeef, delta, delta >> 32),
                   guard, guard, truth * 0xffffffff, calls=("probe_test",))
            for flag in (0, 1):
                args = (flag, tag, delta, delta >> 32)
                truth = int(flag and tag >= 2**31 and delta < -(2**32))
                invoke("choose_flag", args, guard, guard, truth)
                invoke("probe_flag", args, guard, guard, truth * 0xffffffff)
    print(f"Cortex-M4 {level}: 20 internal predicate calls and 80 Boolean ABI calls passed, 40 predicate callbacks passed")

    # The signed pair fills r2:r3, forcing the final Boolean onto the stack.
    for caller, callback in (("mix_flags", "probe_compose"), ("probe_select", "flag_value")):
        for tag in (0, 1, 2**31, 2**32 - 1):
            for first in (0, 1):
                for second in (0, 1):
                    args = (symbols[callback], first, tag, second)
                    want = (tag + first + 2 * second) & 0xffffffff
                    invoke(caller, args, guard, guard, want, calls=(callback,))
    print(f"Cortex-M4 {level}: 32 mixed Boolean callbacks in registers and on the stack passed")

    # The high and low bits of tag select the two stacked flags, giving
    # all sixteen flag combinations independently for each direction.
    for caller, callback in (("mix_wide_flags", "probe_wide_compose"),
                             ("probe_wide_select", "wide_flag_value")):
        for tag in (0, 1, 2**31, 2**32 - 1):
            for first in (0, 1):
                for second in (0, 1):
                    args = (symbols[callback], first, tag, second)
                    mask = first + 2 * second + 4 * (tag < 2**31) + 8 * (tag & 1)
                    invoke(caller, args, guard, guard, (tag + mask) & 0xffffffff, calls=(callback,))
    print(f"Cortex-M4 {level}: 32 eight-input callbacks with four flags passed")

    # The generic helpers return two scalars inside Gown. Only the old
    # integer (or zero for a skipped write) crosses the C boundary.
    for name, fmt, width, values in (
        ("replace_word", "<3I", 4, (0, 2**31, 2**32 - 1)),
        ("replace_signed", "<3q", 8, (-(2**63), -(2**32) - 1, 0, 2**63 - 1)),
    ):
        for flag in (0, 1, 2**32 - 1):
            for old in values:
                for new in values:
                    write = flag and old != new
                    before = struct.pack(fmt, 11, old, 13)
                    after = struct.pack(fmt, 11, new if write else old, 13)
                    args = (ram_base + width, flag, new, new >> 32)
                    invoke(name, args, before, after, old if write else 0, wide=width == 8)
    print(f"Cortex-M4 {level}: 75 generic scalar updates and skips passed")

    targets = tuple(symbols[name] for name in callbacks)
    for word in (0, 1, 2**31, 2**32 - 1):
        before = struct.pack("<6I", 71, word, 13, 17, 19, 73)
        after = struct.pack("<IIqII", 71, word, -4294967297, word, 73)
        invoke("notify", targets, before, after, None, calls=callbacks)
    print(f"Cortex-M4 {level}: four ordered read, report and done sequences passed")

    targets = tuple(symbols[name] for name in packet_callbacks)
    for result in (0, -4294967299, 8589934595, -(2**63), 2**63 - 1):
        block = bytearray([0xa5] * 72)
        struct.pack_into("<q", block, 56, result)
        before = bytes(block)
        struct.pack_into("<IqI", block, 4, 0xffffffff, -4294967297, 7)
        struct.pack_into("<qqI", block, 24, 8589934595, result, 0xffffffff)
        struct.pack_into("<q", block, 48, -8589934593)
        invoke("packet_event", targets, before, bytes(block), result,
               0x1122334455667788, wide=True, calls=packet_callbacks)
    print(f"Cortex-M4 {level}: five mixed-width callback pairs with stack arguments passed")

    # Decode the callback arguments from independent register and stack
    # captures. All the padding and the requested return value stay intact.
    for result in (0, -17179869193, 126701535389, -(2**63), 2**63 - 1):
        block = bytearray([0xa5] * 88)
        struct.pack_into("<q", block, 72, result)
        before = bytes(block)
        struct.pack_into("<Iq", block, 4, 0xffffffff, -4294967297)
        pairs = [(7, 8589934595), (2**31, -8589934593), (11, 17179869191)]
        for i, (word, number) in enumerate(pairs, start=1):
            struct.pack_into("<I", block, 16 * i, word)
            struct.pack_into("<q", block, 16 * i + 8, number)
        invoke("wide_event", (symbols["probe_wide"],), before, bytes(block), result,
               0x1122334455667788, wide=True, calls=wide_callbacks)
    print(f"Cortex-M4 {level}: five eight-input calls with six stack arguments passed")

    # C and Gown both see the middle 24-byte record. Keep nonzero padding
    # and guards on each side to catch an incorrect field offset or width.
    for tag, delta, count in ((0, -4294967298, 42), (2**31 - 1, 2**32, 0xffffffff),
                              (2**31, -5, 7), (0xffffffff, -4294967298, 0xffffffff)):
        packet = bytearray([0xa5] * 72)
        struct.pack_into("<I", packet, 24, tag)
        struct.pack_into("<qI", packet, 32, delta, count)
        before = bytes(packet)
        updated = (count + (tag >= 2**31)) & 0xffffffff
        result = delta + 1 + updated
        struct.pack_into("<qI", packet, 32, result, updated)
        invoke("probe_packet", (ram_base + 24,), before, bytes(packet), result, wide=True)
        invoke("probe_local", (tag,), guard, guard, 0 if tag >= 2**31 else 0xffffffff)

    for second in (11, 0xffffffff):
        words = [1, 2, 3, 0, 0, 0, 7, 8, 9, 10, second, 12]
        before = struct.pack("<12I", *words)
        words[3:6] = [10, (second + 1) & 0xffffffff, 12]
        invoke("probe_words", (ram_base + 12, ram_base + 36),
               before, struct.pack("<12I", *words), None)
    print(f"Cortex-M4 {level}: four borrowed packets, four C locals and two record copies passed")
