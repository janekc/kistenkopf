"""Generate src/sim/gun_offsets.rs from decompiled/models/xsi_info.json.

Muzzle offsets (cells) of each gun's 16-direction stand pose, taken from the
`GunPosition_Right` node of frame 0 (see xsi_info.py for the conversion).

usage: python3 -I gen_gun_offsets.py xsi_info.json src/sim/gun_offsets.rs
"""
import json
import sys

src, dst = sys.argv[1], sys.argv[2]
d = json.load(open(src))
pairs = [
    ("PISTOL", "mPlayer_Default_Handgun_Stand"),
    ("UZI", "mPlayer_Default_UZI_Stand"),
    ("SHOTGUN", "mPlayer_Default_Shotgun_Stand"),
    ("ROCKET", "mPlayer_Default_RocketLauncher_Stand"),
    ("RAILGUN", "mPlayer_Default_Railgun_Stand"),
]
out = [
    "//! Muzzle offsets in cells per 16-direction stand pose, extracted from the",
    "//! XSI model data (`GunPosition_Right` of frame 0, see `tools/re/xsi_info.py`).",
    "//! Generated file: do not edit by hand.",
    "",
]
for name, key in pairs:
    g = d[key]["GunPosition_Right_frame0_cells"]
    assert len(g) == 16, (key, len(g))
    out.append(f"pub const {name}: [[f64; 3]; 16] = [")
    for x, y, z in g:
        out.append(f"    [{x:.4f}, {y:.4f}, {z:.4f}],")
    out.append("];")
    out.append("")
open(dst, "w").write("\n".join(out))
