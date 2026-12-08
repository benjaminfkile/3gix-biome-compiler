//! The water compiler's state map as a source tile of this layer (W9 brief
//! item 2).
//!
//! The module flags an empty overlay tile ENDS (`matter-format.md` section
//! 12.4) only where the state map of the water compiler
//! (`water_tiles::state`) says every quarter degree tile around it is all
//! ocean, so the map must be among the layer's sources. `biome-tiler
//! water-state FILE DIR` checks that `FILE` decodes as a state map of the
//! full fine grid and copies it to `DIR/tiles/water-state.3gwm`
//! ([`state_path`]); [`crate::pyramid::finish`] lists it in the manifest
//! under [`STATE_ID`], the water compiler's id for it, and
//! [`crate::upload`] sends it with the tiles. `synth` writes the map of the
//! synthetic world ([`synthetic`]).

use std::fs;
use std::path::{Path, PathBuf};

use gx_core::manifest::Entry;
use gx_core::sha256::sha256;
use water_tiles::state::{StateMap, TileState};
use water_tiles::Grid as FineGrid;

pub use water_tiles::state::STATE_ID;

use crate::pyramid::{write_atomic, PyramidError, TILES_DIR};

/// The state map's file name in the tiles directory.
pub const STATE_FILE: &str = "water-state.3gwm";

/// The state map's path under the output directory `out`:
/// `tiles/water-state.3gwm`.
pub fn state_path(out: &Path) -> PathBuf {
    out.join(TILES_DIR).join(STATE_FILE)
}

/// Decodes `bytes` as a state map of the full fine grid, or says why not.
pub fn check(bytes: &[u8]) -> Result<StateMap, String> {
    let map = StateMap::decode(bytes).map_err(|e| e.to_string())?;
    if *map.grid() != FineGrid::FINE {
        return Err(format!(
            "a state map of {} by {} tiles, not of the full fine grid",
            map.grid().tile_rows(0),
            map.grid().tile_cols(0)
        ));
    }
    Ok(map)
}

/// Writes `bytes` to [`state_path`] unless it already holds them, after
/// [`check`]. Returns the map's manifest entry.
pub fn write(out: &Path, bytes: &[u8]) -> Result<Entry, String> {
    check(bytes)?;
    let path = state_path(out);
    let hash = sha256(bytes);
    if fs::read(&path).map(|b| sha256(&b)).ok() != Some(hash) {
        write_atomic(&path, bytes).map_err(|e| e.to_string())?;
    }
    Ok(Entry {
        id: STATE_ID,
        sha256: hash,
        length: bytes.len() as u64,
    })
}

/// `biome-tiler water-state FILE DIR`: checks `file` and copies it into
/// `out`.
pub fn import(file: &Path, out: &Path) -> Result<Entry, String> {
    let bytes = fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    write(out, &bytes).map_err(|e| format!("{}: {e}", file.display()))
}

/// The manifest entry of the state map in `out`, or `None` when there is
/// none. A file there that is not a state map of the full fine grid is an
/// error.
pub fn entry(out: &Path) -> Result<Option<Entry>, PyramidError> {
    let path = state_path(out);
    let bytes = match fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(PyramidError::Io(path, e)),
    };
    check(&bytes).map_err(|e| PyramidError::Io(path, std::io::Error::other(e)))?;
    Ok(Some(Entry {
        id: STATE_ID,
        sha256: sha256(&bytes),
        length: bytes.len() as u64,
    }))
}

/// The state map of the synthetic world on the full fine grid: all ocean
/// where [`biome_tiles::fixture::ocean_tile`] proves a tile has no land,
/// stored elsewhere. The module's fixture map is the same.
pub fn synthetic() -> StateMap {
    let g = FineGrid::FINE;
    let (rows, cols) = (g.tile_rows(0), g.tile_cols(0));
    let mut states = Vec::with_capacity(rows as usize * cols as usize);
    for r in 0..rows {
        for c in 0..cols {
            states.push(if biome_tiles::fixture::ocean_tile(rows, cols, r, c) {
                TileState::Ocean
            } else {
                TileState::Stored
            });
        }
    }
    StateMap::new(rows, cols, states).expect("the fine grid's shape")
}
