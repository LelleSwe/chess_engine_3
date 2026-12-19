use std::{fmt::Display, option::Option};

use crate::{engine::Engine, moves::Move, zobrist::Zobrist};

pub struct TranspositionTable {
    pub table: Vec<TTEntry>,
    pub size: usize,
    filled: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeType {
    Exact = 0,
    Alpha = 1,
    Beta = 2,
}

impl From<i32> for NodeType {
    fn from(value: i32) -> Self {
        use NodeType::*;
        match value {
            0 => Exact,
            1 => Alpha,
            2 => Beta,
            _ => unreachable!("{}", value),
        }
    }
}

impl Display for NodeType {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let write = match self {
            Self::Exact => "Exact",
            Self::Alpha => "Alpha",
            Self::Beta => "Beta",
        };
        f.write_str(write)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TTEntry {
    pub hash: u64,
    score_nt: i32,
    pub depth: i16,
    pub best_move: Move,
}

impl TTEntry {
    pub fn new(hash: Zobrist, score: i32, depth: i16, best_move: Move, nodetype: NodeType) -> Self {
        Self {
            hash: hash.to_u64(),
            score_nt: Self::node_score_to_tt(score, nodetype),
            depth,
            best_move,
        }
    }

    fn node_score_to_tt(score: i32, nodetype: NodeType) -> i32 {
        let nt = nodetype as i32;
        (score * 4) | nt
    }

    fn tt_to_node_score(ns: i32) -> (i32, NodeType) {
        let score = ns >> 2;
        let nt: NodeType = (ns & 3).into();
        (score, nt)
    }

    pub fn get_scoretype(&self) -> (i32, NodeType) {
        Self::tt_to_node_score(self.score_nt)
    }
}

impl TranspositionTable {
    pub fn new(size: usize) -> Self {
        let mut vec = Vec::with_capacity(size);
        for _ in 0..size {
            vec.push(TTEntry::new(
                Zobrist(0),
                0,
                -10,
                Move::null(),
                NodeType::Exact,
            ));
        }
        Self {
            table: vec,
            size: size - 1,
            filled: 0,
        }
    }

    pub fn get(&self, hash: Zobrist) -> Option<TTEntry> {
        // let val = unsafe { self.table.get_unchecked(hash.0 as usize & self.mask) };
        let val = self.table.get(hash.0 as usize % self.size).unwrap();
        match val.hash == hash.to_u64() {
            true => Some(*val),
            false => None,
        }
    }

    pub fn get_mut(&mut self, hash: Zobrist) -> Option<&mut TTEntry> {
        let val = unsafe { self.table.get_unchecked_mut(hash.0 as usize % self.size) };
        match val.hash == hash.to_u64() {
            true => Some(val),
            false => None,
        }
    }

    pub fn set(
        &mut self,
        hash: Zobrist,
        score: i32,
        depth: i16,
        best_move: Move,
        node_type: NodeType,
        plies: i32,
    ) {
        let exist = self.get(hash);
        // kinda hacky check but whatever
        if self.table[hash.0 as usize % self.size].depth == -10 {
            self.filled += 1;
        }
        // if !exist.is_some_and(|e| e.depth > depth) {
        let mut entry = TTEntry::new(
            hash,
            Self::score_to_tt(score, plies),
            depth,
            best_move,
            node_type,
        );
        // grasping at straws but maybe this fixes bug idk
        // update didn't fix, but still +15 elo so we ball ig
        if exist.is_some_and(|e| e.hash == hash.to_u64()) && best_move == Move::null() {
            entry.best_move = exist.unwrap().best_move;
        }
        // unsafe { *self.table.get_unchecked_mut(hash.0 as usize & self.mask) = entry };
        *self.table.get_mut(hash.0 as usize % self.size).unwrap() = entry;
        // }
    }

    pub fn clear(&mut self) {
        self.table
            .iter_mut()
            .for_each(|e| *e = TTEntry::new(Zobrist(0), 0, -10, Move::null(), NodeType::Exact))
    }

    pub fn score_to_tt(score: i32, plies: i32) -> i32 {
        if Engine::is_mating_score(score) {
            return score + plies;
        }
        if Engine::gets_mated_score(score) {
            return score - plies;
        }
        score
    }
    pub fn tt_to_score(score: i32, plies: i32) -> i32 {
        if Engine::is_mating_score(score) {
            return score - plies;
        }
        if Engine::gets_mated_score(score) {
            return score + plies;
        }
        score
    }

    pub fn filled_size(&self) -> (usize, usize) {
        (self.filled, self.size)
    }
}

// for perft tt lol
#[cfg(target_has_atomic = "128")]
pub mod perfttt {
    use crate::zobrist::Zobrist;
    use core::sync::atomic::{AtomicU128, Ordering};
    pub struct PerftTT {
        inner: Vec<AtomicU128>,
    }

    impl PerftTT {
        pub fn new(size: usize) -> Self {
            let mut inner = Vec::with_capacity(size);
            for _ in 0..size {
                inner.push(AtomicU128::new(0));
            }
            Self { inner }
        }

        pub fn get(&self, hash: Zobrist) -> Option<(u64, u8)> {
            let idx = hash.0 as usize % self.inner.len();
            let val = self.inner[idx].load(Ordering::Relaxed);
            let ehash = (val >> 64) as u64;
            if ehash != hash.to_u64() {
                None
            } else {
                const DEPTH_MASK: u64 = !(0xff << 56);
                let depth = (val as u64) >> 56;
                let nodes = val as u64 & DEPTH_MASK;
                Some((nodes, depth as u8))
            }
        }

        pub fn try_set(&self, nodes: u64, depth: u8, hash: Zobrist) {
            let idx = hash.0 as usize % self.inner.len();

            let val = (hash.to_u64() as u128) << 64 | ((depth as u128) << 56) | nodes as u128;
            let _ = self.inner[idx].try_update(Ordering::AcqRel, Ordering::Acquire, |curr| {
                if curr as u64 >> 56 > depth as u64 {
                    None
                } else {
                    Some(val)
                }
            });
        }
    }
}

#[cfg(not(target_has_atomic = "128"))]
pub mod perfttt {
    use core::sync::atomic::{AtomicU64, Ordering};
    use std::cell::SyncUnsafeCell;

    use crate::zobrist::Zobrist;
    #[repr(align(16))]
    struct PTTEntry {
        hash: AtomicU64,
        dscore: SyncUnsafeCell<u64>,
    }

    pub struct PerftTT {
        inner: Vec<PTTEntry>,
    }

    impl PerftTT {
        pub fn new(size: usize) -> Self {
            let mut inner = Vec::with_capacity(size);
            for _ in 0..size {
                inner.push(PTTEntry {
                    hash: AtomicU64::new(0),
                    dscore: SyncUnsafeCell::new(0),
                });
            }
            Self { inner }
        }

        pub fn get(&self, hash: Zobrist) -> Option<(u64, u8)> {
            let idx = hash.0 as usize % self.inner.len();
            let (ehash, val) = loop {
                let ret =
                    self.inner[idx]
                        .hash
                        .try_update(Ordering::AcqRel, Ordering::Acquire, |curr| {
                            if curr == 1 { None } else { Some(1) }
                        });
                if ret.is_err() {
                    continue;
                }

                let hash = ret.unwrap();
                let val = unsafe { *self.inner[idx].dscore.get() };
                self.inner[idx].hash.store(hash, Ordering::Relaxed);
                break (hash, val);
            };
            if ehash != hash.to_u64() {
                None
            } else {
                const DEPTH_MASK: u64 = !(0xff << 56);
                let depth = (val as u64) >> 56;
                let nodes = val as u64 & DEPTH_MASK;
                Some((nodes, depth as u8))
            }
        }

        pub fn try_set(&self, nodes: u64, depth: u8, hash: Zobrist) {
            let idx = hash.0 as usize % self.inner.len();

            let val = ((depth as u64) << 56) | nodes as u64;
            let hash = hash.to_u64();
            loop {
                let ret =
                    self.inner[idx]
                        .hash
                        .try_update(Ordering::AcqRel, Ordering::Acquire, |curr| {
                            if curr == 1 { None } else { Some(1) }
                        });
                if ret.is_err() {
                    continue;
                }

                unsafe { *self.inner[idx].dscore.get() = val };
                self.inner[idx].hash.store(hash, Ordering::Relaxed);
                break;
            }
        }
    }
}
