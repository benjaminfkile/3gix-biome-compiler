//! Where this layer ends: the ENDS flag from the water compiler's state map
//! (`matter-format.md` sections 12.4 and 12.5, `client-compute.md` section
//! 2.4, W9 brief item 3).
//!
//! An empty overlay tile of version 3 may say that every tile of the layer
//! below it is empty too, and clients then never ask for those. The
//! pyramid's land fractions cannot promise that (a small island rounds to 0
//! in a coarse tile); the state map of the water compiler can: for every
//! level 0 tile of its fine grid (a quarter degree square) it says whether
//! the tile is all ocean ([`water_tiles::state`]). The map is a source tile
//! of this layer under [`STATE_ID`].
//!
//! A surface key ends the layer ([`ends`]) when every level 0 tile of the
//! map that touches its latitude and longitude box widened on every side by
//! one quad of its level ([`overlay::bounds_widened`], the border the
//! overlay and its parent values can reach) is all ocean. The box of every
//! key below it lies inside that box, so those keys end too. Only `+`,
//! `-`, `*`, `/`, `floor` and the core library's geometry are used.

use std::f64::consts::{FRAC_PI_2, PI};

use gx_core::key::SurfaceKey;
pub use water_tiles::state::{StateMap, TileState, STATE_ID};

use crate::overlay;

/// The widening of a key's box, in quads of its level.
pub const WIDEN_QUADS: i64 = 1;

/// Decodes the state map's bytes.
pub fn decode(bytes: &[u8]) -> Result<StateMap, String> {
    StateMap::decode(bytes).map_err(|e| format!("water state map: {e}"))
}

/// True when every level 0 tile of `map` that touches the box from
/// latitude `la0` to `la1` and longitude `lo0` to `lo1` (radians,
/// longitudes possibly past 180 degrees either way) is all ocean. A box
/// spanning 360 degrees of longitude or more spans every column.
pub fn all_ocean(map: &StateMap, la0: f64, la1: f64, lo0: f64, lo1: f64) -> bool {
    let rows = map.grid().tile_rows(0);
    let cols = map.grid().tile_cols(0);
    let h = PI / f64::from(rows);
    let w = 2.0 * PI / f64::from(cols);
    // A tile touches the box when they share a point, so an edge of the
    // box on a tile edge takes the tiles on both sides: the first row and
    // column are `ceil(x) - 1`, the last `floor(x)`.
    let first = |x: f64| -(-x).floor() - 1.0;
    let fr = |lat: f64| (FRAC_PI_2 - lat) / h;
    let clamp_row = |x: f64| x.clamp(0.0, f64::from(rows - 1)) as u32;
    let (r0, r1) = (clamp_row(first(fr(la1))), clamp_row(fr(la0).floor()));
    let (c0, c1) = if lo1 - lo0 >= 2.0 * PI {
        (0i64, i64::from(cols) - 1)
    } else {
        (
            first((lo0 + PI) / w) as i64,
            ((lo1 + PI) / w).floor() as i64,
        )
    };
    let n = i64::from(cols);
    for r in r0..=r1 {
        for c in c0..=c1.min(c0 + n - 1) {
            if map.state(0, r, c.rem_euclid(n) as u32) != TileState::Ocean {
                return false;
            }
        }
    }
    true
}

/// True when `key` ends the layer (module documentation): its box widened
/// by [`WIDEN_QUADS`] quads touches only all ocean tiles of `map`.
pub fn ends(map: &StateMap, key: &SurfaceKey) -> bool {
    let (la0, la1, lo0, lo1) = overlay::bounds_widened(key, WIDEN_QUADS);
    all_ocean(map, la0, la1, lo0, lo1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_land_tile_is_seen_from_every_side() {
        // 8 by 16 level 0 tiles of 22.5 degrees, all ocean but one.
        let mut s = vec![TileState::Ocean; 128];
        s[3 * 16 + 15] = TileState::Dry;
        let m = StateMap::new(8, 16, s).unwrap();
        let d = PI / 8.0;
        // The land tile: rows from 22.5 to 0 degrees north, the last
        // column, east of 157.5 degrees.
        assert!(!all_ocean(&m, 0.1, 0.2, 2.9, 3.0));
        // Across 180 degrees, from the west.
        assert!(!all_ocean(&m, 0.1, 0.2, -3.2, -3.1));
        assert!(all_ocean(&m, 0.1, 0.2, -3.1, -3.0));
        // Below it, touching its row only at the edge.
        assert!(!all_ocean(&m, -0.2, 0.0, 3.0, 3.1));
        assert!(all_ocean(&m, -0.2, -0.01, 3.0, 3.1));
        // Every longitude.
        assert!(!all_ocean(&m, 0.1, 0.2, -PI - 1.0, PI + 1.0));
        assert!(all_ocean(&m, -FRAC_PI_2, -d, -PI - 1.0, PI + 1.0));
    }
}
