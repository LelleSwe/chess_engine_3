use crate::{
    arrayvec::ArrayVec,
    bitboard::Bitboard,
    board::{Board, Piece, Player},
    movegen::{DefaultMoveGen, MoveGen},
    moves::{Move, MoveList},
};

pub struct MVVLVAMoveList {
    arr: ArrayVec<(Move, i16), 256>,
}

impl MoveList for MVVLVAMoveList {
    fn get(&self, idx: usize) -> Move {
        self.arr.get(idx).0
    }
    fn push(&mut self, elem: Move) {
        self.arr.push((elem, 0));
    }
    fn pop(&mut self) -> Move {
        self.arr.pop().0
    }
    fn last(&self) -> Move {
        self.arr.last().0
    }
    fn drop(&mut self) {
        self.arr.drop();
    }

    fn len(&self) -> usize {
        self.arr.size()
    }
}

/*
 * pub enum Piece {
    NoPiece = 0,
    Pawn = 1,
    Knight = 2,
    Bishop = 3,
    Rook = 4,
    Queen = 5,
    King = 6,
}
*/
const PIECE_VALUES: [i16; 7] = [0, 1, 3, 3, 5, 9, 0];

impl MVVLVAMoveList {
    pub fn new<MG: MoveGen>(board: &Board, movegen: &MG) -> Self {
        let mut ret = Self {
            arr: ArrayVec::new(),
        };
        movegen.generate_captures(board, &mut ret);

        for i in 0..ret.len() {
            let mov = ret.get(i);
            let from = mov.from_sq();
            let to = mov.to_sq();

            let fromp = board.get_piece(Bitboard::from(from));
            let top = board.get_piece(Bitboard::from(to));

            let fromv = PIECE_VALUES[u8::from(fromp) as usize];
            let tov = PIECE_VALUES[u8::from(top) as usize];

            ret.arr.get_borrow_mut(i).1 = 32 * tov - fromv;
        }
        ret.arr.sort_unstable_by(|a, b| b.1.cmp(&a.1));
        ret
    }

    pub fn iter(&self) -> MVVLVAMoveListIter<'_> {
        MVVLVAMoveListIter {
            data: self,
            index: 0,
        }
    }
}

pub struct MVVLVAMoveListIter<'a> {
    data: &'a MVVLVAMoveList,
    index: usize,
}

impl<'a> Iterator for MVVLVAMoveListIter<'a> {
    type Item = &'a Move;
    fn next(&mut self) -> Option<Self::Item> {
        if self.index >= self.data.arr.size() {
            return None;
        }

        let ret = self.data.arr.get_borrow(self.index);
        self.index += 1;
        Some(&ret.0)
    }
}

pub struct BFHHMoveList {
    arr: ArrayVec<Move, 256>,
}

impl MoveList for BFHHMoveList {
    fn get(&self, idx: usize) -> Move {
        self.arr.get(idx)
    }
    fn push(&mut self, elem: Move) {
        self.arr.push(elem);
    }
    fn pop(&mut self) -> Move {
        self.arr.pop()
    }
    fn last(&self) -> Move {
        self.arr.last()
    }
    fn drop(&mut self) {
        self.arr.drop();
    }

    fn len(&self) -> usize {
        self.arr.size()
    }
}
pub struct BFHHMoveListIter<'a> {
    data: &'a BFHHMoveList,
    index: usize,
}

impl<'a> Iterator for BFHHMoveListIter<'a> {
    type Item = &'a Move;
    fn next(&mut self) -> Option<Self::Item> {
        if self.index >= self.data.arr.size() {
            return None;
        }

        let ret = self.data.arr.get_borrow(self.index);
        self.index += 1;
        Some(ret)
    }
}
impl BFHHMoveList {
    pub fn new<MG: MoveGen>(board: &Board, movegen: &MG, bfhh: &BFHHData, player: Player) -> Self {
        let mut ret = Self {
            arr: ArrayVec::new(),
        };
        movegen.generate_quiets(board, &mut ret);

        ret.arr
            .sort_unstable_by_key(|&mov| -bfhh.score(mov, player));
        ret
    }

    pub fn iter(&self) -> BFHHMoveListIter<'_> {
        BFHHMoveListIter {
            data: self,
            index: 0,
        }
    }
}

const BF_INC: u64 = 1;
const HH_INC: u64 = 1;
pub struct BFHHData {
    hh_boards: [[[u64; 64]; 64]; 2],
    bf_boards: [[[u64; 64]; 64]; 2],
}

impl BFHHData {
    pub fn new() -> Self {
        Self {
            hh_boards: [[[0; 64]; 64]; 2],
            bf_boards: [[[0; 64]; 64]; 2],
        }
    }

    pub fn lookup_hh(&self, mov: Move, player: Player) -> u64 {
        let from = mov.from_sq() as usize;
        let to = mov.to_sq() as usize;
        let side = match player {
            Player::White => 0,
            Player::Black => 1,
        };

        self.hh_boards[side][from][to]
    }

    pub fn lookup_bf(&self, mov: Move, player: Player) -> u64 {
        let from = mov.from_sq() as usize;
        let to = mov.to_sq() as usize;
        let side = match player {
            Player::White => 0,
            Player::Black => 1,
        };

        self.bf_boards[side][from][to]
    }

    pub fn incr_hh(&mut self, mov: Move, player: Player) {
        let from = mov.from_sq() as usize;
        let to = mov.to_sq() as usize;
        let side = match player {
            Player::White => 0,
            Player::Black => 1,
        };

        self.hh_boards[side][from][to] += HH_INC
    }

    pub fn incr_bf(&mut self, mov: Move, player: Player) {
        let from = mov.from_sq() as usize;
        let to = mov.to_sq() as usize;
        let side = match player {
            Player::White => 0,
            Player::Black => 1,
        };

        self.bf_boards[side][from][to] += BF_INC
    }

    pub fn score(&self, mov: Move, player: Player) -> i64 {
        let bf = self.lookup_bf(mov, player);
        let bf_rec = if bf == 0 { 1 } else { bf };
        (1024 * self.lookup_hh(mov, player) / bf_rec) as i64
    }
}
