"""Generate freestanding C callers and model the bytes of a middle array element."""
import struct

from layout_cases import LAYOUTS, fields


def offsets(types):
    widths = [4 if ty == "uint32" else 8 for ty in types]
    end, positions = 0, []
    for width in widths:
        start = (end + width - 1) // width * width
        positions.append(start)
        end = start + width
    align = max(widths)
    return positions, align, (end + align - 1) // align * align


def functions():
    return {f"{prefix}{i}" for prefix in ("adjust_layout", "visit_layout")
            for i in range(len(LAYOUTS))}


def generate(work):
    gown = ["package records"]
    c = ["#include <stdint.h>", "#include <stddef.h>"]
    for i, types in enumerate(LAYOUTS):
        name = f"Layout{i}"
        gown += ["@repr(C)", f"type {name} struct {{ {fields(types)} }}",
                 f'export "C" func adjust_layout{i}(p &mut {name}) int64 {{']
        c.append("typedef struct {")
        for j, ty in enumerate(types):
            gown.append(f"    p.v{j} = p.v{j} + {j + 1}")
            c.append(f"    {ty}_t v{j};")
        gown += [f"    return int64(p.v{len(types)-1})", "}"]
        positions, alignment, stride = offsets(types)
        c += [f"}} {name};",
              f'_Static_assert(_Alignof({name}) == {alignment}, "alignment");',
              f'_Static_assert(sizeof({name}) == {stride}, "stride");']
        for j, pos in enumerate(positions):
            c.append(f'_Static_assert(offsetof({name}, v{j}) == {pos}, "field offset");')
        c += [f"int64_t adjust_layout{i}({name} *);",
              f"int64_t visit_layout{i}({name} *rows) {{ return adjust_layout{i}(&rows[1]); }}"]
    (work / "layouts.gown").write_text("\n".join(gown) + "\n")
    (work / "layout_callers.c").write_text("\n".join(c) + "\n")


def run(level, ram, invoke):
    for i, types in enumerate(LAYOUTS):
        positions, align, stride = offsets(types)
        # Put the middle record exactly four bytes off an eight-byte
        # boundary for all-uint32 records, including even field counts.
        base = 8 + (4 if align == 4 and stride % 8 == 0 else 0)
        middle = base + stride
        for overflow in (False, True):
            before = bytearray([0xa5] * (base + 3 * stride + 8))
            after = before.copy()
            for j, (pos, ty) in enumerate(zip(positions, types)):
                if ty == "uint32":
                    fmt = "<I"
                    value = 2**32 - 1 - j // 2 if overflow else 2**31 + j
                    expected = (value + j + 1) % 2**32
                else:
                    fmt = "<q"
                    value = 2**63 - 1 - j // 2 if overflow else -((j + 2) << 32) - j
                    expected = (value + j + 1 + 2**63) % 2**64 - 2**63
                struct.pack_into(fmt, before, middle + pos, value)
                struct.pack_into(fmt, after, middle + pos, expected)
            invoke(f"visit_layout{i}", (ram + base,), bytes(before), bytes(after), expected, wide=True)
    print(f"Cortex-M4 {level}: {len(LAYOUTS)} record layouts, "
          f"{2 * sum(map(len, LAYOUTS))} field updates with padding and guards passed")
