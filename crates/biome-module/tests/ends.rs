//! ENDS never hides land the pyramid has (W9 brief item 3): below every
//! key the module answers with ENDS, the keys compile to the empty overlay
//! tile by the path without the state map.

use std::collections::BTreeMap;

use biome_module::{compile, ends, fixture, overlay};
use biome_tiles::Tile;
use gx_core::key::{ChunkKey, SurfaceKey};
use gx_core::overlay::{decode, encode_empty, Overlay};

/// The face the test walks.
const FACE: u8 = 0;
/// The deepest level of the keys that may carry ENDS.
const TOP_LEVELS: u8 = 5;
/// The deepest level checked below them.
const BOTTOM: u8 = 7;
/// Levels up to this one are checked whole; below it, one key in
/// [`SAMPLE_ONE_IN`] chosen by a fixed seed.
const WHOLE_TO: u8 = 6;
const SAMPLE_ONE_IN: u64 = 4;
/// Fixture tiles kept between keys before the cache is emptied.
const CACHE_TILES: usize = 300;

fn key(level: u8, x: u32, y: u32) -> SurfaceKey {
    SurfaceKey::new(fixture::FRAME_ID, FACE, level, x, y).unwrap()
}

fn children(k: &SurfaceKey) -> [SurfaceKey; 4] {
    let c = [(0, 0), (1, 0), (0, 1), (1, 1)]
        .map(|(dx, dy)| key(k.level + 1, 2 * k.x + dx, 2 * k.y + dy));
    for ch in &c {
        assert_eq!(ch.parent(), Some(*k));
    }
    c
}

/// The answer of the path without the state map is the empty tile.
fn old_path_empty(k: &SurfaceKey, cache: &mut BTreeMap<u64, Tile>) -> bool {
    let ids = overlay::sources(k);
    if cache.len() + ids.len() > CACHE_TILES {
        cache.clear();
    }
    for id in ids {
        cache.entry(id).or_insert_with(|| fixture::tile(id));
    }
    overlay::encode(k, cache).unwrap() == encode_empty(k)
}

/// A fixed pseudo random sequence (a 64 bit linear congruential
/// generator with a fixed seed).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
}

#[test]
fn ends_never_hides_land() {
    let map = fixture::state_map();
    let frame = fixture::frame();
    // The keys that carry ENDS on levels 0 to TOP_LEVELS whose parent does
    // not: every other ENDS key of those levels lies below one of them.
    let mut roots = Vec::new();
    let mut level = vec![key(0, 0, 0)];
    let mut ends_keys = 0;
    for _ in 0..=TOP_LEVELS {
        let mut next = Vec::new();
        for k in &level {
            let answer = compile(&frame, &ChunkKey::Surface(*k), Some(map), &BTreeMap::new());
            if ends::ends(map, k) {
                // The module answers ENDS without reading a pyramid tile.
                let bytes = answer.unwrap();
                assert!(gx_core::overlay::ends(&bytes), "{k}");
                assert_eq!(decode(k, &bytes), Ok(Overlay::Empty(*k)));
                ends_keys += 1;
                if k.parent().is_none_or(|p| !ends::ends(map, &p)) {
                    roots.push(*k);
                }
            } else if k.level < TOP_LEVELS {
                next.extend(children(k));
            }
        }
        level = next;
    }
    assert!(!roots.is_empty());
    // Every ENDS key itself and every key below it down to BOTTOM, whole
    // to WHOLE_TO and sampled below.
    let mut cache = BTreeMap::new();
    let mut rng = Lcg(0x5EED);
    let mut checked = 0;
    for root in roots {
        let mut level = vec![root];
        while let Some(&first) = level.first() {
            for k in &level {
                if first.level <= WHOLE_TO || rng.next().is_multiple_of(SAMPLE_ONE_IN) {
                    assert!(ends::ends(map, k), "{k} below an ENDS key");
                    assert!(old_path_empty(k, &mut cache), "{k} has land");
                    checked += 1;
                }
            }
            if first.level == BOTTOM {
                break;
            }
            level = level.iter().flat_map(children).collect();
        }
    }
    assert!(
        ends_keys > 0 && checked > ends_keys,
        "{ends_keys} {checked}"
    );
}

#[test]
fn coast_and_land_keys_do_not_end() {
    let map = fixture::state_map();
    for k in [
        key(10, 21, 609),
        key(10, 0, 315),
        key(6, 36, 4),
        key(0, 0, 0),
    ] {
        assert!(!ends::ends(map, &k), "{k}");
    }
    // The near coast key is empty without carrying ENDS.
    let k = key(6, 36, 4);
    let bytes = compile(
        &fixture::frame(),
        &ChunkKey::Surface(k),
        Some(map),
        &fixture::tiles(&overlay::sources(&k)),
    )
    .unwrap();
    assert_eq!(bytes, encode_empty(&k));
    // Without the map a key of the frame fails.
    assert!(compile(
        &fixture::frame(),
        &ChunkKey::Surface(k),
        None,
        &BTreeMap::new()
    )
    .is_err());
}
