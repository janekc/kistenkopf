//! Room layouts extracted from the original SWF (`tools/re/rooms.py`).
//!
//! The JSON files are embedded at compile time so the native and WASM builds
//! need no file I/O.

use std::collections::BTreeMap;

use serde::Deserialize;

pub const ROOM_COUNT: usize = 18;

const ROOMS: [&str; ROOM_COUNT] = [
    include_str!("../../assets/maps/room_single_0001.json"),
    include_str!("../../assets/maps/room_single_0002.json"),
    include_str!("../../assets/maps/room_single_0003.json"),
    include_str!("../../assets/maps/room_single_0004.json"),
    include_str!("../../assets/maps/room_single_0005.json"),
    include_str!("../../assets/maps/room_single_0006.json"),
    include_str!("../../assets/maps/room_single_0007.json"),
    include_str!("../../assets/maps/room_single_0008.json"),
    include_str!("../../assets/maps/room_single_0009.json"),
    include_str!("../../assets/maps/room_single_0010.json"),
    include_str!("../../assets/maps/room_single_0011.json"),
    include_str!("../../assets/maps/room_single_0012.json"),
    include_str!("../../assets/maps/room_single_0013.json"),
    include_str!("../../assets/maps/room_single_0014.json"),
    include_str!("../../assets/maps/room_single_0015.json"),
    include_str!("../../assets/maps/room_single_0016.json"),
    include_str!("../../assets/maps/room_single_0017.json"),
    include_str!("../../assets/maps/room_single_0018.json"),
];

const PIECES: &str = include_str!("../../assets/maps/pieces.json");

/// A `Piece.*` scenery instance: registration point in room pixels plus the
/// 2x2 part of its placement matrix.
#[derive(Clone, Debug, Deserialize)]
pub struct PiecePlacement {
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub m: [f64; 4],
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct PlayerSpawn {
    pub cell: [f64; 2],
    pub angle: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct MapData {
    pub name: String,
    pub size_px: [f64; 2],
    pub size_cells: [i32; 2],
    /// Half-open cell rectangles `[x0, y0, x1, y1]` marked solid.
    pub solids: Vec<[i32; 4]>,
    pub pieces: Vec<PiecePlacement>,
    pub player1_spawns: Vec<PlayerSpawn>,
    pub player2_spawns: Vec<PlayerSpawn>,
    pub zombie_spawns: Vec<[f64; 2]>,
    pub devil_spawns: Vec<[f64; 2]>,
    pub barrels: Vec<[f64; 2]>,
    pub walls: Vec<[f64; 2]>,
    pub pickups: Vec<[f64; 2]>,
}

/// Static description of a scenery piece in local pixels.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct PieceInfo {
    /// Bounds of the whole piece artwork (box + shadow).
    pub art_px: [f64; 4],
    /// Bounds of the `_Cover` overlay (the part that hides characters behind it).
    pub cover_px: Option<[f64; 4]>,
    /// Collision footprint.
    pub solid_px: [f64; 4],
}

/// Load room `index` (0-based, `ROOM_Single_000{index+1}`).
pub fn room(index: usize) -> MapData {
    serde_json::from_str(ROOMS[index % ROOM_COUNT]).expect("embedded room JSON is valid")
}

pub fn pieces() -> BTreeMap<String, PieceInfo> {
    serde_json::from_str(PIECES).expect("embedded pieces JSON is valid")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_rooms_parse_and_are_sane() {
        let pieces = pieces();
        for i in 0..ROOM_COUNT {
            let r = room(i);
            assert_eq!(r.name, format!("ROOM_Single_{:04}", i + 1));
            let [w, h] = r.size_cells;
            assert!(w >= 17 && h >= 17, "{} is {w}x{h}", r.name);
            assert!(!r.player1_spawns.is_empty(), "{} has no P1 spawn", r.name);
            assert!(!r.zombie_spawns.is_empty(), "{} has no zombie spawns", r.name);
            for p in &r.pieces {
                assert!(pieces.contains_key(&p.kind), "unknown piece {}", p.kind);
            }
        }
    }

    #[test]
    fn first_room_matches_original_layout() {
        let r = room(0);
        assert_eq!(r.size_cells, [22, 17]);
        assert_eq!(r.barrels.len(), 12);
        assert_eq!(r.pickups.len(), 2);
        assert_eq!(r.player1_spawns[0].cell, [8.5, 8.5]);
    }
}
