#!/usr/bin/env python3
"""Copy of a built engine with another fill for CS_TemporalResolve1_Alpha.

The rule at 0x354 of 34992f2b65a789a5 (crates/larp-shader/src/emit/by_hash/code.rs)
makes a traced ray that came back black count as a sample in glass and water. This
writes a copy of an engine that has the rule, with its words swapped for:

  title  the console's words: the uniform squares, if that is their cause
  show   traced black rays painted bright green, in every glass and water surface

One look at a window settles the cause: green where the squares were means the
rays around them were traced and black; squares without green mean another cause.
The words are part of the shader cache's key, so each copy translates that one
program for itself and leaves the others alone.

  python -I tools/rd/glass_fill.py <engine.exe> title|show <copy.exe>
"""

import struct
import sys

FIX = [
    0xF000170A, 0x00051015, 0x00000013,  # image_load v[16:18] (the colour)
    0xD5480016, 0x02053117,  # v_bfe_u32 v22, v23, 24, 1
    0xD5480014, 0x02053317,  # v_bfe_u32 v20, v23, 25, 1
    0x7E2E6F17,  # v_not_b32 v23, v23
    0x362E2EFF, 0x20000000,  # v_and_b32 v23, 0x20000000, v23
    0x20222F11,  # v_max_f32 v17, v17, v23
]
NOP = 0xBF800000
WORDS = {
    "title": FIX[:7] + [NOP] * 4,
    "show": FIX[:3]
    + [
        0xD5540018, 0x044A2310,  # v_max3_f32 v24, v16, v17, v18
        0x7C243080,  # v_cmpx_eq_f32 exec, 0, v24
        0x362E2EFF, 0x20000000,  # v_and_b32 v23, 0x20000000, v23
        0x7DA42E80,  # v_cmpx_eq_u32 exec, 0, v23
        0x7E2202FF, 0x41800000,  # v_mov_b32 v17, 16.0
    ],
}


def pack(words):
    return struct.pack(f"<{len(words)}I", *words)


def main():
    if len(sys.argv) != 4 or sys.argv[2] not in WORDS:
        sys.exit(__doc__)
    source, mode, copy = sys.argv[1:]
    with open(source, "rb") as f:
        engine = f.read()
    places = engine.count(pack(FIX))
    if places != 1:
        sys.exit(f"{source}: the rule's words are there {places} times, expected once")
    with open(copy, "xb") as f:
        f.write(engine.replace(pack(FIX), pack(WORDS[mode])))
    print(f"{copy}: {mode}")


if __name__ == "__main__":
    main()
