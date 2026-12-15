use core::{clone::Clone, cmp::Ord, convert::From, iter::Iterator};

use crate::{
    arrayvec::ArrayVec,
    bitboard::Bitboard,
    board::{Board, Piece, Player},
    movegen::MoveGen,
    moves::{Move, MoveList},
    search::SearchData,
};

// prob fine?
const MAX_KILLERS: usize = 2;
const KILLER_VAL: i32 = i32::MAX;
#[derive(Debug, Clone)]
pub struct KillerData {
    table: [Move; MAX_KILLERS],
}

impl KillerData {
    pub fn new() -> Self {
        Self {
            table: [Move::null(); MAX_KILLERS],
        }
    }

    pub fn write(&mut self, mov: Move) {
        if !self.read(mov) {
            let mut tmp = self.table[0];
            self.table[0] = mov;
            for i in 1..MAX_KILLERS {
                let tmp2 = tmp;
                tmp = self.table[i];
                self.table[i] = tmp2;
            }
        }
    }

    pub fn read(&self, mov: Move) -> bool {
        self.table.contains(&mov)
    }

    pub fn clear(&mut self) {
        // from amber's old message in ep discord
        // killers are all local, so from a very far away branch they won't help
        // so we discard the later ones when writing
        // so they can't interfere with ordering for non-local nodes
        // smth like that anyway
        self.table.iter_mut().for_each(|e| *e = Move::null());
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

pub struct HistoryData {
    main_hist: [[[i16; 64]; 64]; 2],
    // tryna reverse engineer ts from discord history atp
    // big ass table. Would this mean that n-ply conthist requires 1.5kb*n size?
    // https://discord.com/channels/435943710472011776/882956631514689597/1521118972953624729
    // cool trick, but rust multiple mutable would destroy me. Could custom idx tho
    // https://discord.com/channels/435943710472011776/882956631514689597/1521117818555207762
    // don't know about the pawn thing, but makes sense ig. So not 1.5kb*n. Just 1.5kb^2
    // https://discord.com/channels/435943710472011776/882956631514689597/1514277102286012416
    // 638kb * n size?? Depth 26 and that's my stc tt size. must be wrong
    // https://discord.com/channels/435943710472011776/882956631514689597/1481002761352118362
    // might just hack my way around null piece (bc nmp) with 7-size table
    pub conthist: [[[[i32; 64]; 7]; 2]; 64 * 7 * 2],
}

impl HistoryData {
    pub fn new() -> Self {
        Self {
            main_hist: [[[0; 64]; 64]; 2],
            conthist: [[[[0; 64]; 7]; 2]; 64 * 7 * 2],
        }
    }

    pub fn lookup_hh(
        &self,
        mov: Move,
        pc: Piece,
        stm: Player,
        sdata: &SearchData,
        plies: usize,
    ) -> i32 {
        let from = mov.from_sq() as usize;
        let to = mov.to_sq() as usize;
        let stm = match stm {
            Player::White => 0,
            Player::Black => 1,
        };

        if plies >= 1
            // && sdata[plies - 2].piece != Piece::NoPiece
            && sdata[plies - 1].piece != Piece::NoPiece
            && sdata[plies].piece != Piece::NoPiece
        {
            self.main_hist[stm][from][to] as i32 + sdata.cont_get(plies - 1)[stm][pc as usize][to]
            // + sdata.cont_get(plies - 2)[stm][pc as usize][to]
        } else {
            self.main_hist[stm][from][to] as i32
        }
    }

    pub fn clamp(base: i16, bonus: i16) -> i16 {
        const MAX: i16 = 16384;
        let clamped = bonus.min(MAX).max(-MAX) as i32;

        (base as i32 + clamped as i32 - base as i32 * clamped.abs() / MAX as i32) as i16
    }

    pub fn update_main(&mut self, mov: Move, player: Player, bonus: i32) {
        let from = mov.from_sq() as usize;
        let to = mov.to_sq() as usize;
        let side = match player {
            Player::White => 0,
            Player::Black => 1,
        };
        self.main_hist[side][from][to] = Self::clamp(self.main_hist[side][from][to], bonus as i16)
    }

    pub fn score(
        &self,
        mov: Move,
        pc: Piece,
        stm: Player,
        sdata: &SearchData,
        plies: usize,
    ) -> i32 {
        self.lookup_hh(mov, pc, stm, sdata, plies) as i32
    }

    pub fn decay(&mut self) {
        self.main_hist.iter_mut().for_each(|e1| {
            e1.iter_mut()
                .for_each(|e2| e2.iter_mut().for_each(|e3| *e3 /= 2))
        });
    }

    pub fn clear(&mut self) {
        self.main_hist.iter_mut().for_each(|e1| {
            e1.iter_mut()
                .for_each(|e2| e2.iter_mut().for_each(|e3| *e3 = 0))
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

#[derive(Debug, PartialEq, Eq, Copy, Clone)]
enum Stage {
    TT,
    GoodCapture,
    Killer,
    Quiet,
    BadCapture,
    Done,
}

// this will be mega implementation defined
pub struct MultiList {
    stage: Stage,
    tt: Option<Move>,
    pub captures: ArrayVec<(Move, i16), 256>,
    see_vals: ArrayVec<bool, 256>,
    pub wb_pin: (Bitboard, Bitboard),
    cap_idx: usize,
    cap_gend: bool,
    skip_bad: bool,
    bad_see_cut: i16,
    pub quiets: ArrayVec<(Move, i32), 256>,
    pub qui_idx: usize,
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

    pub fn next(
        &mut self,
        board: &Board,
        mg: &MoveGen,
        sdata: &SearchData,
        plies: usize,
    ) -> Option<Move> {
        if self.stage == Stage::TT {
            self.stage = Stage::GoodCapture;
            if self.tt.is_some() {
                return self.tt;
            }
        }
        if self.stage == Stage::GoodCapture {
            if !self.cap_gend {
                self.generate_captures(mg, board);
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
                self.generate_quiets(mg, board, sdata, plies);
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

    pub fn generate_captures(&mut self, mg: &MoveGen, board: &Board) {
        self.cap_gend = true;
        let stage = self.stage;
        self.stage = Stage::GoodCapture;
        mg.generate_captures(board, self);
        self.stage = stage;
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

            i += 1;
        }
        self.captures.sort_unstable_by_key(|k| -k.1);
    }

    pub fn generate_quiets(
        &mut self,
        mg: &MoveGen,
        board: &Board,
        sdata: &SearchData,
        plies: usize,
    ) {
        self.qui_gend = true;
        let stage = self.stage;
        self.stage = Stage::Quiet;
        mg.generate_quiets(board, self);
        self.stage = stage;
        let mut i = 0;
        while i < self.quiets.size() {
            let mw = self.quiets.get_borrow_mut(i);
            let mov = mw.0;
            let pc = board.get_piece(Bitboard::from(mov.from_sq()));

            // I guess killers are just a part of quiets now
            mw.1 = if sdata[plies].killer.read(mov) {
                KILLER_VAL
            } else {
                sdata.hh.score(mov, pc, board.player, sdata, plies)
            };
            i += 1;
        }
        self.quiets.sort_unstable_by_key(|e| -e.1);
    }
}
