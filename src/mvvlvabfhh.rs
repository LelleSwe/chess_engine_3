use core::{
    cmp::{
        Ord,
        Ordering::{self, *},
    },
    iter::Iterator,
};

use crate::{
    arrayvec::ArrayVec,
    bitboard::Bitboard,
    board::{Board, Player},
    movegen::MoveGen,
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
        for i in 0..ret.arr.size() as usize {
            let mw = &mut ret.arr[i];
            let mov = mw.0;
            let from = mov.from_sq();
            let to = mov.to_sq();

            let fromp = board.get_piece(Bitboard::from(from));
            let top = board.get_piece(Bitboard::from(to));

            let fromv = PIECE_VALUES[u8::from(fromp) as usize];
            let tov = PIECE_VALUES[u8::from(top) as usize];

            mw.1 = 32 * tov - fromv;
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
    type Item = Move;
    fn next(&mut self) -> Option<Self::Item> {
        if self.index >= self.data.arr.size() {
            return None;
        }

        let ret = self.data.arr.get_borrow(self.index);
        self.index += 1;
        Some(*ret)
    }
}
impl BFHHMoveList {
    pub fn new<MG: MoveGen>(board: &Board, movegen: &MG, bfhh: &BFHHData) -> Self {
        let mut ret = Self {
            arr: ArrayVec::new(),
        };
        movegen.generate_quiets(board, &mut ret);

        ret.arr
            .sort_unstable_by_key(|&mov| -bfhh.score(mov, board.player));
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

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum MoveKind {
    Capture,
    Quiet,
}

impl MoveKind {
    pub fn is_quiet(&self) -> bool {
        match self {
            Self::Quiet => true,
            Self::Capture => false,
        }
    }

    pub fn is_capture(&self) -> bool {
        match self {
            Self::Quiet => false,
            Self::Capture => true,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub struct MoveWrap {
    pub mov: Move,
    pub score: i32,
}

#[derive(Debug, PartialEq, Eq, Copy, Clone)]
enum Stage {
    TT,
    GoodCapture,
    Quiet,
    BadCapture,
    Done,
}

// this will be mega implementation defined
pub struct MultiList {
    stage: Stage,
    tt: Option<Move>,
    captures: ArrayVec<MoveWrap, 256>,
    cap_idx: usize,
    cap_gend: bool,
    quiets: ArrayVec<MoveWrap, 256>,
    qui_idx: usize,
    qui_gend: bool,
}

impl MoveList for MultiList {
    fn get(&self, idx: usize) -> Move {
        panic!("undefined op");
        // self.arr.get(idx).mov
    }
    fn push(&mut self, elem: Move) {
        if let Some(tt) = self.tt
            && tt == elem
        {
            return;
        }
        match self.stage == Stage::Quiet {
            true => self.quiets.push(MoveWrap {
                mov: elem,
                score: 0,
            }),
            false => self.captures.push(MoveWrap {
                mov: elem,
                score: 0,
            }),
        }
    }
    fn pop(&mut self) -> Move {
        panic!("undefined op");
        // self.arr.pop().mov
    }
    fn last(&self) -> Move {
        panic!("undefined op");
        // self.arr.last().mov
    }
    fn drop(&mut self) {
        panic!("undefined op");
        // self.arr.drop();
    }

    fn len(&self) -> usize {
        self.captures.size() + self.quiets.size()
    }
}

impl MultiList {
    pub fn new(tt_move: Option<Move>) -> Self {
        Self {
            stage: Stage::TT,
            tt: tt_move,
            captures: ArrayVec::new(),
            cap_idx: 0,
            cap_gend: false,
            quiets: ArrayVec::new(),
            qui_gend: false,
            qui_idx: 0,
        }
    }

    pub fn next<MG: MoveGen>(&mut self, board: &Board, mg: &MG, bfhh: &BFHHData) -> Option<Move> {
        if self.stage == Stage::TT {
            self.stage = Stage::GoodCapture;
            if self.tt.is_some() {
                return self.tt;
            }
        }
        if self.stage == Stage::GoodCapture {
            if !self.cap_gend {
                self.cap_gend = true;
                mg.generate_captures(board, self);
                let mut i = 0;
                while i < self.captures.size() {
                    let mw = self.captures.get_borrow_mut(i);
                    let mov = mw.mov;
                    let from = mov.from_sq();
                    let to = mov.to_sq();

                    let fromp = board.get_piece(Bitboard::from(from));
                    let top = board.get_piece(Bitboard::from(to));

                    let fromv = PIECE_VALUES[u8::from(fromp) as usize];
                    let tov = PIECE_VALUES[u8::from(top) as usize];

                    mw.score = (32 * tov - fromv) as i32;
                    i += 1;
                }
                self.captures.sort_unstable_by_key(|e| -e.score);
            }

            if self.cap_idx < self.captures.size()
            /*&& self.captures[self.cap_idx].score >= 0*/
            {
                let ret = Some(self.captures[self.cap_idx].mov);
                self.cap_idx += 1;
                return ret;
            } else {
                self.stage = Stage::Quiet
            }
        }
        if self.stage == Stage::Quiet {
            if !self.qui_gend {
                self.qui_gend = true;
                mg.generate_quiets(board, self);
                let mut i = 0;
                while i < self.quiets.size() {
                    let mw = self.quiets.get_borrow_mut(i);
                    let mov = mw.mov;

                    mw.score = bfhh.score(mov, board.player) as i32;
                    i += 1;
                }
                self.quiets.sort_unstable_by_key(|e| -e.score);
            }

            if self.qui_idx < self.quiets.size() {
                let ret = Some(self.quiets[self.qui_idx].mov);
                self.qui_idx += 1;
                return ret;
            } else {
                self.stage = Stage::BadCapture
            }
        }

        // if self.stage == Stage::BadCapture {
        //     if self.cap_idx < self.captures.size() {
        //         let ret = Some(self.captures[self.cap_idx].mov);
        //         self.cap_idx += 1;
        //         return ret;
        //     } else {
        //         self.stage = Stage::Done
        //     }
        // }

        None
    }

    pub fn is_quiet(&self) -> bool {
        self.stage == Stage::Quiet
    }

    // pub fn iter(&self) -> MultiListIter<'_> {
    //     MultiListIter {
    //         data: self,
    //         cidx: 0,
    //         qidx: 0,
    //     }
    // }
}
// pub struct MultiListIter<'a> {
//     data: &'a MultiList,
//     cidx: usize,
//     qidx: usize,
// }
//
// impl<'a> Iterator for MultiListIter<'a> {
//     type Item = &'a MoveWrap;
//     fn next(&mut self) -> Option<Self::Item> {}
// }
