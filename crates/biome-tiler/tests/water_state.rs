//! The water state map as a source tile: the check, the copy, the
//! manifest entry, and a directory without it.

use std::fs;
use std::path::{Path, PathBuf};

use biome_tiler::pyramid::{finish, Options, MANIFEST_FILE};
use biome_tiler::synth::synth;
use biome_tiler::water_state::{self, import, state_path, STATE_ID};
use biome_tiles::Grid;
use gx_core::manifest;
use gx_core::sha256::sha256;
use water_tiles::state::{StateMap, TileState};

fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&d);
    d
}

fn opts() -> Options {
    Options {
        threads: 2,
        progress: false,
    }
}

/// 480 by 960 samples: a small pyramid of the same world.
fn small() -> Grid {
    Grid::new(480, 960).unwrap()
}

#[test]
fn synth_lists_the_map_and_finish_without_it_does_not() {
    let d = dir("water-state-synth");
    let (report, _, _) = synth(&d, small(), opts()).unwrap();
    assert!(report.water_state);
    let m = manifest::decode(&fs::read(d.join(MANIFEST_FILE)).unwrap()).unwrap();
    let bytes = fs::read(state_path(&d)).unwrap();
    let e = m.entries().iter().find(|e| e.id == STATE_ID).unwrap();
    assert_eq!((e.sha256, e.length), (sha256(&bytes), bytes.len() as u64));
    assert_eq!(bytes, water_state::synthetic().encode());
    let counts = water_state::synthetic().level0_counts();
    assert!(counts[1] > 0 && counts[2] > 0, "{counts:?}");
    // Without the map, finish still runs and lists no such entry.
    fs::remove_file(state_path(&d)).unwrap();
    let r = finish(&d, small(), opts()).unwrap();
    assert!(!r.water_state);
    assert_eq!(r.tiles + 1, report.tiles);
    let m = manifest::decode(&fs::read(d.join(MANIFEST_FILE)).unwrap()).unwrap();
    assert!(m.entries().iter().all(|e| e.id != STATE_ID));
}

#[test]
fn water_state_checks_and_copies() {
    let d = dir("water-state-import");
    let src = dir("water-state-src");
    fs::create_dir_all(&src).unwrap();
    // A full grid map is copied.
    let full = StateMap::uniform(&water_tiles::Grid::FINE, TileState::Ocean).encode();
    let file = src.join("state.3gwm");
    fs::write(&file, &full).unwrap();
    let e = import(&file, &d).unwrap();
    assert_eq!(e.id, STATE_ID);
    assert_eq!(fs::read(state_path(&d)).unwrap(), full);
    // A map of a smaller grid, or bytes that are no map, are refused.
    let small = StateMap::new(8, 16, vec![TileState::Dry; 128])
        .unwrap()
        .encode();
    fs::write(&file, &small).unwrap();
    assert!(import(&file, &dir("water-state-refused")).is_err());
    fs::write(&file, b"not a map").unwrap();
    assert!(import(&file, &dir("water-state-refused")).is_err());
}
