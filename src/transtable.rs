use crate::{moves::Move, zobrist::Zobrist};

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
    ) {
        let exist = self.get(hash);
        if !exist.is_some_and(|e| e.depth > depth) {
            let entry = TTEntry {
                hash,
                score,
                depth,
                best_move,
                node_type,
            };
            // unsafe { *self.table.get_unchecked_mut(hash.0 as usize & self.mask) = entry };
            *self.table.get_mut(hash.0 as usize & self.mask).unwrap() = entry;
        }
    }
}
