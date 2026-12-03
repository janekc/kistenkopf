"""Extract Boxhead 2Play room layouts from an FFDec swf2xml dump.

Replicates what CWorld.InitThings does at runtime:
  * every World_Init_* clip (also those nested inside Piece.* sprites) registers
    itself; its position is the clip's registration point in room space,
    converted to cells by dividing by CMap_Cell.mCellSize (32 px);
  * CWorld_Init_CollisionSolid marks cells [round(p1), round(p1 + size))
    as solid, where size is the clip's _width/_height in its parent's space;
  * the room area is the `_Size` clip (sprite 98, 640x480 at scale 1).

usage: python3 -I rooms.py boxhead.xml out_dir
Writes one JSON per room plus index.json.
"""
import json
import math
import os
import sys
import xml.etree.ElementTree as ET

CELL = 32.0
SRC, OUT = sys.argv[1], sys.argv[2]
os.makedirs(OUT, exist_ok=True)
root = ET.parse(SRC).getroot()

names, chars = {}, {}
for it in root.iter("item"):
    t = it.get("type")
    if t == "ExportAssetsTag":
        names.update(zip((x.text for x in it.find("tags")), (x.text for x in it.find("names"))))
    elif t == "DefineSpriteTag":
        chars[it.get("spriteId")] = it
    elif t and t.startswith("DefineShape"):
        chars[it.get("shapeId")] = it


def mat_of(m):
    """Flash matrix -> (a, b, c, d, tx, ty) with x' = a x + c y + tx, y' = b x + d y + ty."""
    if m is None:
        return (1.0, 0.0, 0.0, 1.0, 0.0, 0.0)
    g = lambda k, d=0.0: float(m.get(k, d))
    a = g("scaleX", 1.0) if m.get("hasScale") == "true" else 1.0
    d = g("scaleY", 1.0) if m.get("hasScale") == "true" else 1.0
    b = g("rotateSkew0") if m.get("hasRotate") == "true" else 0.0
    c = g("rotateSkew1") if m.get("hasRotate") == "true" else 0.0
    return (a, b, c, d, g("translateX") / 20.0, g("translateY") / 20.0)


def mul(p, q):
    """p * q (apply q first, then p)."""
    a1, b1, c1, d1, x1, y1 = p
    a2, b2, c2, d2, x2, y2 = q
    return (
        a1 * a2 + c1 * b2,
        b1 * a2 + d1 * b2,
        a1 * c2 + c1 * d2,
        b1 * c2 + d1 * d2,
        a1 * x2 + c1 * y2 + x1,
        b1 * x2 + d1 * y2 + y1,
    )


def apply(m, x, y):
    a, b, c, d, tx, ty = m
    return (a * x + c * y + tx, b * x + d * y + ty)


def placements(cid):
    spr = chars.get(cid)
    if spr is None or spr.get("type") != "DefineSpriteTag":
        return []
    out = []
    for ch in spr.find("subTags"):
        if ch.get("type") in ("PlaceObject2Tag", "PlaceObject3Tag") and ch.get("characterId"):
            out.append((ch.get("characterId"), mat_of(ch.find("matrix")), ch.get("name")))
        if ch.get("type") == "ShowFrameTag":
            break  # first frame only
    return out


_bounds_cache = {}


def bounds(cid):
    """Local bounding box (xmin, ymin, xmax, ymax) in px of a character."""
    if cid in _bounds_cache:
        return _bounds_cache[cid]
    it = chars.get(cid)
    res = None
    if it is not None and it.get("type").startswith("DefineShape"):
        b = it.find("shapeBounds")
        res = tuple(int(b.get(k)) / 20.0 for k in ("Xmin", "Ymin", "Xmax", "Ymax"))
    elif it is not None:
        xs, ys = [], []
        for ccid, m, _ in placements(cid):
            cb = bounds(ccid)
            if cb is None:
                continue
            for px, py in ((cb[0], cb[1]), (cb[2], cb[1]), (cb[0], cb[3]), (cb[2], cb[3])):
                x, y = apply(m, px, py)
                xs.append(x)
                ys.append(y)
        if xs:
            res = (min(xs), min(ys), max(xs), max(ys))
    _bounds_cache[cid] = res
    return res


def size_in_parent(cid, m):
    """MovieClip _width/_height: bounds transformed by the clip's own matrix."""
    b = bounds(cid)
    pts = [apply(m, x, y) for x, y in ((b[0], b[1]), (b[2], b[1]), (b[0], b[3]), (b[2], b[3]))]
    return (max(p[0] for p in pts) - min(p[0] for p in pts), max(p[1] for p in pts) - min(p[1] for p in pts))


def js_round(v):
    """ActionScript Math.round: floor(v + 0.5)."""
    return int(math.floor(v + 0.5))


def angle_of(m):
    """MovieClip _rotation in radians from a matrix (atan2(b, a))."""
    a, b = m[0], m[1]
    return math.atan2(b, a)


def piece_info(cid):
    """Static info for a Piece.* sprite: art bounds and collision rect (local px)."""
    art = None
    cover = None
    solid = None
    for ccid, m, nm in placements(cid):
        cname = names.get(ccid, "")
        if cname == "World_Init_CollisionSolid":
            w, h = size_in_parent(ccid, m)
            solid = (m[4], m[5], m[4] + w, m[5] + h)
        elif nm == "_Cover":
            cb = bounds(ccid)
            if cb:
                x0, y0 = apply(m, cb[0], cb[1])
                x1, y1 = apply(m, cb[2], cb[3])
                cover = (x0, y0, x1, y1)
        else:
            art = bounds(ccid)
    return {"art_px": art, "cover_px": cover, "solid_px": solid}


PIECES = {}
for cid, nm in names.items():
    if nm.startswith("Piece."):
        PIECES[nm[len("Piece."):]] = piece_info(cid)

index = []
for cid, nm in sorted(names.items(), key=lambda kv: kv[1]):
    if not nm.startswith("ROOM_"):
        continue
    room = {
        "name": nm,
        "size_px": None,
        "solids": [],
        "pieces": [],
        "player1_spawns": [],
        "player2_spawns": [],
        "zombie_spawns": [],
        "devil_spawns": [],
        "barrels": [],
        "walls": [],
        "pickups": [],
        "unknown": [],
    }

    def visit(ccid, m, nm_inst, depth):
        cname = names.get(ccid, "")
        x, y = m[4], m[5]
        cell = [x / CELL, y / CELL]
        centre = [math.floor(cell[0]) + 0.5, math.floor(cell[1]) + 0.5]
        if cname == "World_Init_CollisionSolid":
            w, h = size_in_parent(ccid, LOCAL[0])
            p1 = (js_round(x / CELL), js_round(y / CELL))
            p2 = (js_round((x + w) / CELL), js_round((y + h) / CELL))
            room["solids"].append([p1[0], p1[1], p2[0], p2[1]])
        elif cname == "World_Init_Player1":
            room["player1_spawns"].append({"cell": centre, "angle": angle_of(m)})
        elif cname == "World_Init_Player2":
            room["player2_spawns"].append({"cell": centre, "angle": angle_of(m)})
        elif cname == "World_Init_Zombie":
            room["zombie_spawns"].append(centre)
        elif cname == "World_Init_Devil":
            room["devil_spawns"].append(centre)
        elif cname == "World_Init_Barrel":
            room["barrels"].append(centre)
        elif cname == "World_Init_Wall":
            room["walls"].append(centre)
        elif cname == "World_Init_Pickup":
            room["pickups"].append(centre)
        elif cname.startswith("Piece."):
            room["pieces"].append({"kind": cname[len("Piece."):], "x": x, "y": y, "m": [round(v, 5) for v in m[:4]]})
        elif nm_inst == "_Size":
            w, h = size_in_parent(ccid, LOCAL[0])
            room["size_px"] = [round(w, 3), round(h, 3)]
            return
        elif depth == 0:
            room["unknown"].append({"cid": ccid, "x": x, "y": y})
        if cname.startswith("Piece."):
            for gcid, gm, gnm in placements(ccid):
                LOCAL[0] = gm
                visit(gcid, mul(m, gm), gnm, depth + 1)

    LOCAL = [None]
    for ccid, m, nm_inst in placements(cid):
        LOCAL[0] = m
        visit(ccid, m, nm_inst, 0)
    w, h = room["size_px"]
    room["size_cells"] = [js_round(w / CELL), js_round(h / CELL)]
    with open(os.path.join(OUT, nm.lower() + ".json"), "w") as fh:
        json.dump(room, fh, indent=1)
    index.append({
        "name": nm,
        "size_cells": room["size_cells"],
        "solids": len(room["solids"]),
        "pieces": len(room["pieces"]),
        "p1": len(room["player1_spawns"]),
        "p2": len(room["player2_spawns"]),
        "zombie": len(room["zombie_spawns"]),
        "devil": len(room["devil_spawns"]),
        "barrel": len(room["barrels"]),
        "wall": len(room["walls"]),
        "pickup": len(room["pickups"]),
        "unknown": len(room["unknown"]),
    })

with open(os.path.join(OUT, "pieces.json"), "w") as fh:
    json.dump(PIECES, fh, indent=1)
for row in index:
    print(row)
