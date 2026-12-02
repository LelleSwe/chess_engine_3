use core::fmt::Display;

use crate::{engine::Engine, moves::Move, zobrist::Zobrist};

pub struct TranspositionTable {
    pub table: Vec<TTEntry>,
    pub mask: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeType {
    Exact,
    Alpha,
    Beta,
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
    pub hash: Zobrist,
    pub score: i32,
    pub depth: i16,
    pub best_move: Move,
    pub node_type: NodeType,
}

impl TranspositionTable {
    pub fn new(size: usize) -> Result<Self, ()> {
        if !size.is_power_of_two() {
            return Err(());
        }
        let mut vec = Vec::with_capacity(size);
        for _ in 0..size {
            vec.push(TTEntry {
                hash: Zobrist(0),
                score: 0,
                depth: 0,
                best_move: Move::null(),
                node_type: NodeType::Exact,
            });
        }
        Ok(Self {
            table: vec,
            mask: size - 1,
        })
    }

    pub fn get(&self, hash: Zobrist) -> Option<TTEntry> {
        // let val = unsafe { self.table.get_unchecked(hash.0 as usize & self.mask) };
        let val = self.table.get(hash.0 as usize & self.mask).unwrap();
        match val.hash == hash {
            true => Some(*val),
            false => None,
        }
    }

    pub fn get_mut(&mut self, hash: Zobrist) -> Option<&mut TTEntry> {
        let val = unsafe { self.table.get_unchecked_mut(hash.0 as usize & self.mask) };
        match val.hash == hash {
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
        if !exist.is_some_and(|e| e.depth > depth) {
            let mut entry = TTEntry {
                hash,
                score: Self::score_to_tt(score, plies),
                depth,
                best_move,
                node_type,
            };
            // grasping at straws but maybe this fixes bug idk
            // update didn't fix, but still +15 elo so we ball ig
            if exist.is_some_and(|e| e.hash == hash) && best_move == Move::null() {
                entry.best_move = exist.unwrap().best_move;
            }
            // unsafe { *self.table.get_unchecked_mut(hash.0 as usize & self.mask) = entry };
            *self.table.get_mut(hash.0 as usize & self.mask).unwrap() = entry;
        }
    }

    pub fn clear(&mut self) {
        self.table.iter_mut().for_each(|e| {
            *e = TTEntry {
                hash: Zobrist(0),
                score: 0,
                depth: 0,
                best_move: Move::null(),
                node_type: NodeType::Exact,
            }
        })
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
}
