//! Shared AI search primitives: Zobrist hashing, bounded transposition table,
//! and alpha-beta search configuration.

use crate::rng::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScoreBound {
    Exact,
    Lower,
    Upper,
}

#[derive(Debug, Clone, Copy)]
pub struct TtEntry<M: Copy> {
    pub key: u64,
    pub depth: i8,
    pub score: i32,
    pub bound: ScoreBound,
    pub best_move: Option<M>,
}

/// Fixed-capacity direct-mapped Zobrist transposition table (~1-2 MB in WASM).
pub struct TranspositionTable<M: Copy> {
    entries: Vec<Option<TtEntry<M>>>,
    mask: usize,
}

impl<M: Copy> TranspositionTable<M> {
    pub fn with_power_of_two(pow2: u32) -> Self {
        let size = 1usize << pow2.clamp(10, 20);
        Self {
            entries: vec![None; size],
            mask: size - 1,
        }
    }

    pub fn clear(&mut self) {
        self.entries.fill(None);
    }

    #[inline]
    pub fn probe(&self, key: u64) -> Option<TtEntry<M>> {
        let slot = self.entries[(key as usize) & self.mask]?;
        if slot.key == key { Some(slot) } else { None }
    }

    #[inline]
    pub fn store(
        &mut self,
        key: u64,
        depth: i8,
        score: i32,
        bound: ScoreBound,
        best_move: Option<M>,
    ) {
        let idx = (key as usize) & self.mask;
        let replace = match self.entries[idx] {
            None => true,
            Some(old) => old.key != key || depth >= old.depth || bound == ScoreBound::Exact,
        };
        if replace {
            self.entries[idx] = Some(TtEntry {
                key,
                depth,
                score,
                bound,
                best_move,
            });
        }
    }
}

/// Deterministic Zobrist key table for board games.
#[derive(Debug, Clone)]
pub struct ZobristTable {
    keys: Vec<u64>,
    pub side_to_move: u64,
    pub stride: usize,
}

impl ZobristTable {
    pub fn new(squares: usize, piece_kinds: usize, seed: u64) -> Self {
        let mut rng = Rng::from_seed(seed);
        let total = squares * piece_kinds;
        let mut keys = Vec::with_capacity(total);
        for _ in 0..total {
            keys.push(rng.next_u64());
        }
        Self {
            keys,
            side_to_move: rng.next_u64(),
            stride: piece_kinds,
        }
    }

    #[inline]
    pub fn key(&self, square: usize, piece_kind: usize) -> u64 {
        self.keys[square * self.stride + piece_kind]
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AlphaBetaConfig {
    pub max_depth: i8,
    pub max_nodes: u32,
    /// Random jitter applied at Easy/Normal tiers for believable non-robotic play.
    pub noise_cp: i32,
}

impl AlphaBetaConfig {
    pub const fn new(max_depth: i8, max_nodes: u32, noise_cp: i32) -> Self {
        Self {
            max_depth,
            max_nodes,
            noise_cp,
        }
    }
}
