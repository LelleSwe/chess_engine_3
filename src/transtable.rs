use core::{
    convert::{From, Into},
    fmt::Display,
};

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
    pub hash: Zobrist,
    score_nt: i32,
    pub depth: i16,
    pub best_move: Move,
}

impl TTEntry {
    pub fn new(hash: Zobrist, score: i32, depth: i16, best_move: Move, nodetype: NodeType) -> Self {
        Self {
            hash,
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
        match val.hash == hash {
            true => Some(*val),
            false => None,
        }
    }

    pub fn get_mut(&mut self, hash: Zobrist) -> Option<&mut TTEntry> {
        let val = unsafe { self.table.get_unchecked_mut(hash.0 as usize % self.size) };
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
        if exist.is_some_and(|e| e.hash == hash) && best_move == Move::null() {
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
