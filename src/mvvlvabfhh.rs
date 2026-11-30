use core::{
    clone::Clone,
    cmp::{
        Ord,
        Ordering::{self, *},
        Reverse,
    },
    iter::{Iterator, from_fn},
};

use crate::{
    arrayvec::ArrayVec,
    bitboard::Bitboard,
    board::{Board, Piece, Player},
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
    pub fn new(board: &Board, movegen: &MoveGen) -> Self {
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

pub struct HHMoveList {
    arr: ArrayVec<Move, 256>,
}

impl MoveList for HHMoveList {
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
pub struct HHMoveListIter<'a> {
    data: &'a HHMoveList,
    index: usize,
}

impl<'a> Iterator for HHMoveListIter<'a> {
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
impl HHMoveList {
    pub fn new(board: &Board, movegen: &MoveGen, hh: &HHData) -> Self {
        let mut ret = Self {
            arr: ArrayVec::new(),
        };
        movegen.generate_quiets(board, &mut ret);

        ret.arr
            .sort_unstable_by_key(|&mov| -hh.score(mov, board.player));
        ret
    }

    pub fn iter(&self) -> HHMoveListIter<'_> {
        HHMoveListIter {
            data: self,
            index: 0,
        }
    }
}

const HH_INC: i64 = 1;
pub struct HHData {
    hh_boards: [[[i64; 64]; 64]; 2],
}

impl HHData {
    pub fn new() -> Self {
        Self {
            hh_boards: [[[0; 64]; 64]; 2],
        }
    }

    pub fn lookup_hh(&self, mov: Move, player: Player) -> i64 {
        let from = mov.from_sq() as usize;
        let to = mov.to_sq() as usize;
        let side = match player {
            Player::White => 0,
            Player::Black => 1,
        };

        self.hh_boards[side][from][to]
    }

    pub fn update(&mut self, mov: Move, player: Player, bonus: i32) {
        let from = mov.from_sq() as usize;
        let to = mov.to_sq() as usize;
        let side = match player {
            Player::White => 0,
            Player::Black => 1,
        };

        const MAX: i64 = 16384;
        let bonus = bonus as i64;
        let clamped = bonus.min(MAX).max(-MAX);
        self.hh_boards[side][from][to] +=
            clamped - self.hh_boards[side][from][to] * clamped.abs() / MAX;
    }

    pub fn score(&self, mov: Move, player: Player) -> i64 {
        self.lookup_hh(mov, player) as i64
    }

    pub fn decay(&mut self) {
        self.hh_boards.iter_mut().for_each(|e1| {
            e1.iter_mut()
                .for_each(|e2| e2.iter_mut().for_each(|e3| *e3 /= 2))
        });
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

// #[derive(Debug, PartialEq, Eq, Copy, Clone)]
// pub struct MoveWrap {
//     pub mov: Move,
//     pub score: i32,
// }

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
    captures: ArrayVec<(Move, i16), 256>,
    see_vals: ArrayVec<bool, 256>,
    wb_pin: (Bitboard, Bitboard),
    cap_idx: usize,
    cap_gend: bool,
    skip_bad: bool,
    bad_see_cut: i16,
    quiets: ArrayVec<(Move, i16), 256>,
    qui_idx: usize,
    qui_gend: bool,
    skip_quiet: bool,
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
            true => self.quiets.push((elem, 0)),
            false => self.captures.push((elem, 0)),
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
            see_vals: ArrayVec::new(),
            wb_pin: (Bitboard(0), Bitboard(0)),
            cap_idx: 0,
            cap_gend: false,
            skip_bad: false,
            bad_see_cut: 0,
            quiets: ArrayVec::new(),
            qui_gend: false,
            qui_idx: 0,
            skip_quiet: false,
        }
    }

    pub fn next(&mut self, board: &Board, mg: &MoveGen, hh: &HHData) -> Option<Move> {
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

                // like truly horribly ugly, but it's much faster so idk
                let white_pin = MoveGen::pin_idea(board, board.white_king.into(), Player::White);
                let black_pin = MoveGen::pin_idea(board, board.black_king.into(), Player::Black);
                let wb_pin = (white_pin, black_pin);
                self.wb_pin = wb_pin;
                while i < self.captures.size() {
                    let mw = self.captures.get_borrow_mut(i);
                    let mov = mw.0;
                    let from = mov.from_sq();
                    let to = mov.to_sq();

                    let fromp = board.get_piece(Bitboard::from(from));
                    let top = board.get_piece(Bitboard::from(to));

                    let fromv = PIECE_VALUES[u8::from(fromp) as usize];
                    let tov = PIECE_VALUES[u8::from(top) as usize];
                    mw.1 = 32 * tov - fromv;
                    // should I just add an unsafe set_size function?
                    self.see_vals.push(false);

                    // maybe classing en passant as capture bad idea idk idc fuck en passant
                    // realised the if !skip_bad thing is super stupid and wrong
                    // if !self.skip_bad {
                    // wonder why the full see is faster than threshold. Idk
                    // mw.1 = MoveGen::see(board, wb_pin, mov) as i16;
                    // mw.1 += 1024
                    //     * (MoveGen::see_threshold(board, wb_pin, mov, self.bad_see_cut as i32)
                    //         as i16);
                    // }
                    i += 1;
                }
                // let cmp = |a: &(Move, i16, i16), b: &(Move, i16, i16)| match a.2.cmp(&b.2) {
                //     Greater => Greater,
                //     Less => Less,
                //     Equal => a.1.cmp(&b.1),
                // };
                self.captures.sort_unstable_by_key(|k| -k.1);
            }

            while self.cap_idx < self.captures.size() {
                // "this fucking thing" - some youtube electrician who did not see the code but I
                // thought of him when I came up with the phrase from how it made me feel to cook
                // what do I have to fuck with to make ts fast. If we trigger beta cutoff at any
                // point before last move, then we skip having to compute the see_threshold for
                // that move, which should save some time. Too bad I'm doing this in the same patch
                // that fixes my pin/king-recap failing see impl so I don't know the elo improvement from doing
                // it but fuck it I'll just tank the sprt uncertainty
                self.see_vals[self.cap_idx] = MoveGen::see_threshold(
                    board,
                    self.wb_pin,
                    self.captures[self.cap_idx].0,
                    self.bad_see_cut as i32,
                );
                if self.see_vals[self.cap_idx] {
                    let ret = Some(self.captures[self.cap_idx].0);
                    self.cap_idx += 1;
                    return ret;
                }
                self.cap_idx += 1;
            }
            self.stage = Stage::Quiet;
            self.cap_idx = 0;
        }
        if self.stage == Stage::Quiet && self.skip_quiet {
            self.stage = Stage::BadCapture;
        }
        if self.stage == Stage::Quiet {
            if !self.qui_gend {
                self.qui_gend = true;
                mg.generate_quiets(board, self);
                let mut i = 0;
                while i < self.quiets.size() {
                    let mw = self.quiets.get_borrow_mut(i);
                    let mov = mw.0;

                    mw.1 = hh.score(mov, board.player) as i16;
                    i += 1;
                }
                self.quiets.sort_unstable_by_key(|e| -e.1);
            }

            if self.qui_idx < self.quiets.size() {
                let ret = Some(self.quiets[self.qui_idx].0);

                self.qui_idx += 1;
                return ret;
            } else {
                self.stage = Stage::BadCapture
            }
        }

        if self.stage == Stage::BadCapture && self.skip_bad {
            self.stage = Stage::Done;
        }
        if self.stage == Stage::BadCapture {
            while self.cap_idx < self.captures.size() {
                if !self.see_vals[self.cap_idx] {
                    let ret = Some(self.captures[self.cap_idx].0);
                    self.cap_idx += 1;
                    return ret;
                }
                self.cap_idx += 1;
            }
            self.stage = Stage::Done
        }

        None
    }

    pub fn is_quiet(&self) -> bool {
        self.stage == Stage::Quiet
    }

    pub fn is_capture(&self) -> bool {
        use Stage::*;
        match self.stage {
            GoodCapture => true,
            BadCapture => true,
            _ => false,
        }
    }

    pub fn captures(&self) -> impl Iterator<Item = Move> {
        self.captures.iter().map(|e| e.0)
    }

    pub fn quiets(&self) -> impl Iterator<Item = Move> {
        self.quiets.iter().map(|e| e.0)
    }

    pub fn skip_quiets(&mut self) {
        self.skip_quiet = true
    }

    pub fn skip_bad_capts(&mut self) {
        self.skip_bad = true
    }

    pub fn set_bad_see_cut(&mut self, score: i16) {
        self.bad_see_cut = score
    }
}
