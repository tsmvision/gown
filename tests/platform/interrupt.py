"""Inject a synthetic event between Thumb instructions of the transfer loop."""
import struct

# The test supplies exception entry and return. The vector, adapter, Gown
# handler and return through the link register execute from the linked image.
SAVED = (0, 1, 2, 3, 12, 14)
STATE = 80
INITIAL = 0xfffffffe
CANARIES = (0x13579bdf, 0xfedcba98)


def vector(code, flash):
    address, = struct.unpack_from("<I", code, 16 * 4)
    handler = address & ~1
    marker = handler - flash - 2
    if not address & 1 or not 0 <= marker < len(code) - 2 or code[marker:marker+2] != b"\x03\xbe":
        raise SystemExit("bad synthetic interrupt vector or return marker")
    return handler


def initialize(memory):
    memory.write(STATE, 20, struct.pack("<5I", CANARIES[0], 0, INITIAL, CANARIES[1], 0))


def verify(memory, expected_count):
    before, count, digest, after, sequence = struct.unpack("<5I", memory.read(STATE, 20))
    expected = INITIAL
    for event in range(1, expected_count + 1):
        expected = (expected * 33 + event) & 0xffffffff
    if (before, after) != CANARIES or (count, digest, sequence) != (expected_count, expected, expected_count):
        raise SystemExit(f"bad event state after {expected_count} events: {count}, {digest}, {sequence}")


def inject(cpu, memory, ram, handler, event):
    regs = cpu.registers
    sp = regs.get_sp()
    top = sp - ram
    if top % 8 or not STATE + 128 <= top <= 8192:
        raise SystemExit("unexpected transfer stack position")
    snapshot = tuple(regs.get(i) for i in range(15))
    resume = regs.pc_store_value()
    flags = regs.cpsr.value
    # Hold the suspended caller's registers in a test frame on the RAM stack.
    frame = struct.pack("<8I", *(snapshot[i] for i in SAVED), resume, flags)
    live_stack = bytes(memory.read(top, 8192 - top))
    transfer = bytes(memory.read(0, STATE))
    memory.write(top - len(frame), len(frame), frame)
    memory.write(STATE + 16, 4, struct.pack("<I", event))
    regs.set_sp(sp - len(frame))
    regs.set_lr((handler - 2) | 1)
    regs.branch_to(handler)
    for _ in range(96):
        if regs.pc_store_value() == handler - 2:
            break
        cpu.emulate_cycle()
    else:
        raise SystemExit("event adapter failed to return")
    saved = memory.read(top - len(frame), len(frame))
    if saved != frame or regs.get_sp() != sp - len(frame):
        raise SystemExit("event handler damaged its return frame")
    if memory.read(top, 8192 - top) != live_stack or memory.read(0, STATE) != transfer:
        raise SystemExit("event handler modified suspended transfer state")
    words = struct.unpack("<8I", saved)
    for r, value in zip(SAVED, words):
        regs.set(r, value)
    regs.set_sp(sp)
    regs.cpsr.value = words[7]
    regs.branch_to(words[6])
    if tuple(regs.get(i) for i in range(15)) != snapshot or regs.pc_store_value() != resume or regs.cpsr.value != flags:
        raise SystemExit("suspended context did not survive the event")
    verify(memory, event)
