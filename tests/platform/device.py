"""Ordered 32-bit transactions for the synthetic Thumb peripheral."""
import struct

BASE = 0x40000000

# Limit, expected committed count, return code and exact bus operations.
# Offsets 0, 4 and 12 are read-only. Offset 8 is write-only.
CASES = {
    "zero budget": (0, 0, 1, []),
    "idle": (2, 0, 0, [(0, 0)]),
    "read error": (2, 0, 2, [(0, 9)]),
    "limit": (1, 1, 1, [(0, 1), (4, 41), (8, 42), (12, 1)]),
    "wrap then idle": (3, 2, 0, [
        (0, 1), (4, 0xffffffff), (8, 0), (12, 1),
        (0, 1), (4, 0), (8, 1), (12, 1), (0, 0),
    ]),
    "partial write": (3, 1, 3, [
        (0, 1), (4, 10), (8, 11), (12, 1),
        (0, 1), (4, 20), (8, 21), (12, 0),
    ]),
}


class Device:
    def __init__(self, case):
        self.case = case
        self.limit, self.count, self.status, self.events = CASES[case]
        self.position = 0

    def transaction(self, access, write):
        offset, width = access
        if width != 4 or write != (offset == 8) or self.position >= len(self.events):
            raise SystemExit(f"{self.case}: unexpected access {access}, write={write}")
        expected, value = self.events[self.position]
        if offset != expected:
            raise SystemExit(f"{self.case}: expected offset {expected}, got {offset}")
        self.position += 1
        return value

    def __getitem__(self, access):
        return struct.pack("<I", self.transaction(access, False))

    def __setitem__(self, access, data):
        expected = self.transaction(access, True)
        actual, = struct.unpack("<I", data)
        if actual != expected:
            raise SystemExit(f"{self.case}: expected write {expected}, got {actual}")

    def verify(self, count, status):
        if self.position != len(self.events):
            raise SystemExit(f"{self.case}: missed device accesses after {self.position}")
        if (count, status) != (self.count, self.status):
            raise SystemExit(f"{self.case}: unexpected count {count}, status {status}")
