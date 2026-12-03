"""Summarise the XSI character data exported from sprite 755.

For every `var mName = ...` block in the model data script it reports the
number of directions, frames per direction, mTilt, and (where present) the
per-direction XSIInfo vPosition of GunPosition_Right / Hand_Left / Hand_Right
on frame 0, converted the way CDrawPrimitive_XSI_DI.FillXSIInfo does:
    v = vPosition * mGlobalScale(0.35)
    n = (v.x, PFactor * v.y, -v.z) / 32       (PFactor = -sin(mTilt rad))

usage: python3 -I xsi_info.py xsi_model_data.as > xsi_info.json
"""
import json
import math
import re
import sys

src = open(sys.argv[1], encoding="utf-8", errors="replace").read()
GLOBAL_SCALE = 0.35


def match_bracket(s, i):
    """s[i] is '[' or '{'; return index just past its matching close."""
    depth = 0
    in_str = None
    j = i
    while j < len(s):
        ch = s[j]
        if in_str:
            if ch == "\\":
                j += 2
                continue
            if ch == in_str:
                in_str = None
        elif ch in "\"'":
            in_str = ch
        elif ch in "[{":
            depth += 1
        elif ch in "]}":
            depth -= 1
            if depth == 0:
                return j + 1
        j += 1
    raise ValueError("unbalanced")


def top_level_items(s, i):
    """s[i] == '['; return list of (start, end) spans of its top-level elements."""
    end = match_bracket(s, i)
    items = []
    j = i + 1
    while j < end - 1:
        while s[j] in " \n\r\t,":
            j += 1
        if j >= end - 1:
            break
        if s[j] in "[{":
            k = match_bracket(s, j)
        else:
            k = j
            while s[k] not in ",]":
                k += 1
        items.append((j, k))
        j = k
    return items


out = {}
last_rot = None  # (start, end) of the most recent `var mRotations = [...]`
tilt = 45.0
pos = 0
pat = re.compile(r"var (m[A-Za-z0-9_]+) = ")
while True:
    m = pat.search(src, pos)
    if not m:
        break
    name = m.group(1)
    vstart = m.end()
    if src[vstart] in "[{":
        vend = match_bracket(src, vstart)
    else:
        vend = src.index(";", vstart)
    pos = vend
    if name == "mRotations":
        last_rot = (vstart, vend)
        continue
    if name == "mXSIInfo":
        t = re.search(r"mTilt:(-?[0-9.]+)", src[vstart:vend])
        if t:
            tilt = float(t.group(1))
        continue
    if name == "mMaterials" or "mRotations:mRotations" not in src[vstart:vend] or last_rot is None:
        continue
    info = {"tilt": tilt}
    dirs = top_level_items(src, last_rot[0])
    info["directions"] = len(dirs)
    info["frames"] = len(top_level_items(src, dirs[0][0])) if dirs else 0
    pfactor = -math.sin(tilt)
    for part in ("GunPosition_Right", "Hand_Left", "Hand_Right"):
        offs = []
        for d0, d1 in dirs:
            fr = top_level_items(src, d0)
            f0 = src[fr[0][0]:fr[0][1]]
            k = f0.find(part + ":{")
            if k < 0:
                continue
            seg = f0[k:match_bracket(f0, k + len(part) + 1)]
            pm = re.search(r"XSIInfo:\{vPosition:\{mX:(-?[0-9.e]+),mY:(-?[0-9.e]+),mZ:(-?[0-9.e]+)\}", seg)
            if pm:
                vx, vy, vz = (float(v) * GLOBAL_SCALE for v in pm.groups())
                offs.append([round(vx / 32, 4), round(pfactor * vy / 32, 4), round(-vz / 32, 4)])
        if offs:
            info[part + "_frame0_cells"] = offs
    out[name] = info

json.dump(out, sys.stdout, indent=1)
