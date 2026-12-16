use core::convert::Into;
use core::fmt;
use std::fmt::Write;
use std::{
    fmt::Display,
    hash::Hash,
    ops::{BitAnd, BitOr, Not},
};

use crate::moves::DefaultMoveList;
use crate::{bitboard::*, moves::Move, zobrist::Zobrist};

pub const RANKS: [Bitboard; 8] = {
    let mut ranks = [Bitboard(0); 8];
    let mut i = 0;
    while i < 8 {
        let bb = 0xFFu64 << (i * 8);
        ranks[i as usize] = Bitboard(bb);
        i += 1;
    }

    ranks
};

pub const FILES: [Bitboard; 8] = {
    let mut ranks = [Bitboard(0); 8];
    let mut i = 0;
    while i < 8 {
        let bb = 0x0101010101010101u64 << i;
        ranks[i as usize] = Bitboard(bb);
        i += 1;
    }

    ranks
};

pub const DIAGONALS: [Bitboard; 64] = {
    let mut ret: [Bitboard; 64] = [Bitboard::default(); 64];
    let mut row = 0i32;

    while row < 8 {
        let mut col = 0i32;
        while col < 8 {
            let diagonal = {
                let mut bb = 0u64;
                let mut offset = -9i32;
                while offset < 7 {
                    offset += 1;
                    if row + offset < 0
                        || row + offset >= 8
                        || col + offset < 0
                        || col + offset >= 8
                    {
                        continue;
                    }

                    bb |= 1u64 << (8 * (row + offset) + (col + offset));
                }
                bb
            };

            ret[(row * 8 + col) as usize] = Bitboard(diagonal);

            col += 1;
        }
        row += 1;
    }
    ret
};
pub const ANTI_DIAGONALS: [Bitboard; 64] = {
    let mut ret: [Bitboard; 64] = [Bitboard::default(); 64];
    let mut row = 0i32;

    while row < 8 {
        let mut col = 0i32;
        while col < 8 {
            let anti_diagonal = {
                let mut bb = 0u64;
                let mut offset = -9i32;
                while offset < 7 {
                    offset += 1;
                    if row - offset < 0
                        || row - offset >= 8
                        || col + offset < 0
                        || col + offset >= 8
                    {
                        continue;
                    }

                    bb |= 1u64 << (8 * (row - offset) + (col + offset));
                }
                bb
            };
            ret[(row * 8 + col) as usize] = Bitboard(anti_diagonal);

            col += 1;
        }
        row += 1;
    }
    ret
};

#[repr(u64)]
pub enum File {
    A = FILES[0].get(),
    B = FILES[1].get(),
    C = FILES[2].get(),
    D = FILES[3].get(),
    E = FILES[4].get(),
    F = FILES[5].get(),
    G = FILES[6].get(),
    H = FILES[7].get(),
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Eq, Ord)]
pub enum Piece {
    NoPiece = 0,
    Pawn = 1,
    Knight = 2,
    Bishop = 3,
    Rook = 4,
    Queen = 5,
    King = 6,
}

impl Piece {
    pub fn format_short(&self) -> &'static str {
        match self {
            Self::NoPiece => "",
            Self::Pawn => "p",
            Self::Knight => "n",
            Self::Bishop => "b",
            Self::Rook => "r",
            Self::Queen => "q",
            Self::King => "k",
        }
    }
}

const impl From<u8> for Piece {
    fn from(value: u8) -> Self {
        unsafe { *(&value as *const u8 as *const Self) }
    }
}

const impl From<Piece> for u8 {
    fn from(value: Piece) -> Self {
        unsafe { *(&value as *const Piece as *const Self) }
    }
}

impl Display for Piece {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ret = match self {
            Self::NoPiece => "None",
            Self::Pawn => "Pawn",
            Self::Knight => "Knight",
            Self::Bishop => "Bishop",
            Self::King => "King",
            Self::Queen => "Queen",
            Self::Rook => "Rook",
        };
        f.write_str(ret)
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Castle {
    NoCastle = 0,
    Short = 1,
    Long = 2,
    Both = 3,
}

impl From<u8> for Castle {
    fn from(value: u8) -> Self {
        unsafe { *(&value as *const u8 as *const Self) }
    }
}

impl From<Castle> for u8 {
    fn from(value: Castle) -> Self {
        unsafe { *(&value as *const Castle as *const Self) }
    }
}

impl BitAnd for Castle {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self::Output {
        let res = u8::from(self) & u8::from(rhs);
        res.into()
    }
}

impl BitOr for Castle {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self::Output {
        let res = u8::from(self) | u8::from(rhs);
        res.into()
    }
}

impl Display for Castle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoCastle => f.write_str("None"),
            Self::Short => f.write_str("King-side castle"),
            Self::Long => f.write_str("Queen-side castle"),
            Self::Both => f.write_str("Both sides castle"),
        }
    }
}

impl Castle {
    // unsafe saved some 4-5 instructions
    pub fn add_short(&mut self) {
        let mut rep: u8 = u8::from(*self);
        rep |= 1;
        *self = Self::from(rep);
    }

    pub fn add_long(&mut self) {
        let mut rep: u8 = u8::from(*self);
        rep |= 2;
        *self = Self::from(rep);
    }

    pub fn remove_short(&mut self) {
        let mut rep: u8 = u8::from(*self);
        rep &= 2;
        *self = Self::from(rep);
    }

    pub fn remove_long(&mut self) {
        let mut rep: u8 = u8::from(*self);
        rep &= 1;
        *self = Self::from(rep);
    }

    pub fn remove_both(&mut self) {
        *self = Castle::NoCastle
    }

    pub fn add_both(&mut self) {
        *self = Castle::Both
    }

    pub fn has_short(&self) -> bool {
        let rep: u8 = u8::from(*self);
        rep & 1 == 1
    }

    pub fn has_long(&self) -> bool {
        let rep: u8 = u8::from(*self);
        rep & 2 == 2
    }
}

#[rustfmt::skip]
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Square {
    A1, B1, C1, D1, E1, F1, G1, H1,
    A2, B2, C2, D2, E2, F2, G2, H2,
    A3, B3, C3, D3, E3, F3, G3, H3,
    A4, B4, C4, D4, E4, F4, G4, H4,
    A5, B5, C5, D5, E5, F5, G5, H5,
    A6, B6, C6, D6, E6, F6, G6, H6,
    A7, B7, C7, D7, E7, F7, G7, H7,
    A8, B8, C8, D8, E8, F8, G8, H8,
}

impl Square {
    pub fn rank(&self) -> u8 {
        (*self as u8) / 8
    }
    pub fn file(&self) -> u8 {
        (*self as u8) % 8
    }

    pub fn to_bb(&self) -> Bitboard {
        Bitboard::from(*self)
    }

    pub fn write_str_lower(&self, buf: &mut impl Write) -> Result<(), fmt::Error> {
        let rank: u8 = u8::from(*self) / 8;
        let file: u8 = u8::from(*self) % 8;

        let rstr = match file {
            0 => "a",
            1 => "b",
            2 => "c",
            3 => "d",
            4 => "e",
            5 => "f",
            6 => "g",
            7 => "h",
            _ => panic!("Invalid rank"),
        };
        write!(buf, "{}{}", rstr, rank + 1)?;
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Player {
    White,
    Black,
}

impl Not for Player {
    type Output = Self;
    fn not(self) -> Self::Output {
        match self {
            Self::White => Self::Black,
            Self::Black => Self::White,
        }
    }
}

impl From<bool> for Player {
    fn from(value: bool) -> Self {
        match value {
            true => Self::Black,
            false => Self::White,
        }
    }
}

impl From<Player> for bool {
    fn from(value: Player) -> Self {
        match value {
            Player::White => false,
            Player::Black => true,
        }
    }
}

const impl From<Bitboard> for Square {
    fn from(value: Bitboard) -> Self {
        Self::from(value.bitscan_lsb() as u8)
    }
}

const impl From<u8> for Square {
    fn from(value: u8) -> Self {
        unsafe { *(&value as *const u8 as *const Self) }
    }
}

impl From<Square> for u8 {
    fn from(value: Square) -> Self {
        unsafe { *(&value as *const Square as *const Self) }
    }
}

#[derive(Debug, Clone, Eq)]
pub struct Board {
    pub white_pawn: Bitboard,
    pub white_knight: Bitboard,
    pub white_bishop: Bitboard,
    pub white_rook: Bitboard,
    pub white_queen: Bitboard,
    pub white_king: Bitboard,
    pub white_combined: Bitboard,
    pub black_pawn: Bitboard,
    pub black_knight: Bitboard,
    pub black_bishop: Bitboard,
    pub black_rook: Bitboard,
    pub black_queen: Bitboard,
    pub black_king: Bitboard,
    pub black_combined: Bitboard,
    pub white_castle: Castle,
    pub black_castle: Castle,
    pub enp_square: Bitboard,
    pub player: Player,
    pub hash: Zobrist,
    pub move50: u16,
    pub fmove: u16,
}

impl Board {
    /// Generates an empty board with no pieces.
    pub fn get_empty() -> Self {
        let mut board = Board {
            white_pawn: Bitboard::from(0),
            white_knight: Bitboard::from(0),
            white_bishop: Bitboard::from(0),
            white_rook: Bitboard::from(0),
            white_queen: Bitboard::from(0),
            white_king: Bitboard::from(0),
            white_combined: Bitboard::from(0),
            black_pawn: Bitboard::from(0),
            black_knight: Bitboard::from(0),
            black_bishop: Bitboard::from(0),
            black_rook: Bitboard::from(0),
            black_queen: Bitboard::from(0),
            black_king: Bitboard::from(0),
            black_combined: Bitboard::from(0),
            white_castle: Castle::NoCastle,
            black_castle: Castle::NoCastle,
            enp_square: Bitboard::default(),
            player: Player::White,
            hash: Zobrist::default(),
            move50: 0,
            fmove: 1,
        };

        board.hash = Zobrist::derive(&board);
        board
    }

    pub fn get_piece(&self, pos: Bitboard) -> Piece {
        let mut ret = Piece::NoPiece;
        if self.white_combined & pos != Bitboard::from(0) {
            if pos & self.white_pawn != Bitboard::from(0) {
                ret = Piece::Pawn;
            }
            if pos & self.white_knight != Bitboard::from(0) {
                ret = Piece::Knight;
            }
            if pos & self.white_bishop != Bitboard::from(0) {
                ret = Piece::Bishop;
            }
            if pos & self.white_rook != Bitboard::from(0) {
                ret = Piece::Rook;
            }
            if pos & self.white_queen != Bitboard::from(0) {
                ret = Piece::Queen;
            }
            if pos & self.white_king != Bitboard::from(0) {
                ret = Piece::King;
            }
        }
        if self.black_combined & pos != Bitboard::from(0) {
            if pos & self.black_pawn != Bitboard::from(0) {
                ret = Piece::Pawn;
            }
            if pos & self.black_knight != Bitboard::from(0) {
                ret = Piece::Knight;
            }
            if pos & self.black_bishop != Bitboard::from(0) {
                ret = Piece::Bishop;
            }
            if pos & self.black_rook != Bitboard::from(0) {
                ret = Piece::Rook;
            }
            if pos & self.black_queen != Bitboard::from(0) {
                ret = Piece::Queen;
            }
            if pos & self.black_king != Bitboard::from(0) {
                ret = Piece::King;
            }
        }
        ret
    }

    pub fn flip_piece(&mut self, player: Player, piece: Piece, pos: Bitboard) {
        match player {
            Player::White => {
                self.white_combined ^= pos;
                match piece {
                    Piece::Pawn => self.white_pawn ^= pos,
                    Piece::Knight => self.white_knight ^= pos,
                    Piece::Bishop => self.white_bishop ^= pos,
                    Piece::Rook => self.white_rook ^= pos,
                    Piece::Queen => self.white_queen ^= pos,
                    Piece::King => self.white_king ^= pos,
                    Piece::NoPiece => panic!("Attemted to flip none-piece for white at\n{}", pos),
                }
            }
            Player::Black => {
                self.black_combined ^= pos;
                match piece {
                    Piece::Pawn => self.black_pawn ^= pos,
                    Piece::Knight => self.black_knight ^= pos,
                    Piece::Bishop => self.black_bishop ^= pos,
                    Piece::Rook => self.black_rook ^= pos,
                    Piece::Queen => self.black_queen ^= pos,
                    Piece::King => self.black_king ^= pos,
                    Piece::NoPiece => panic!("Attemted to flip none-piece for black at\n{}", pos),
                }
            }
        }
        self.hash.flip_piece(player, piece, pos);
    }

    pub fn make_move(&mut self, mov: Move) -> &mut Self {
        let promote = mov.promotion();
        let from_sq = mov.from_sq();
        let from_bb = Bitboard::from(from_sq);
        let to_sq = mov.to_sq();
        let to_bb = Bitboard::from(to_sq);
        let pc = self.get_piece(from_bb);
        let capture = self.get_piece(to_bb);

        // 50 move rule
        // pawn push, capture, castling
        // should be all irreversible, right?
        self.move50 += 1;
        if pc == Piece::Pawn || capture != Piece::NoPiece {
            self.move50 = 0;
        }

        // if previous en passant square, remove that shit
        self.hash.flip_enp(self.enp_square);
        // en passant
        if pc == Piece::Pawn && to_bb & self.enp_square != Bitboard::from(0) {
            match self.player {
                Player::White => self.flip_piece(
                    !self.player,
                    Piece::Pawn,
                    Bitboard::from(Square::from(to_sq as u8 - 8)),
                ),
                Player::Black => self.flip_piece(
                    !self.player,
                    Piece::Pawn,
                    Bitboard::from(Square::from(to_sq as u8 + 8)),
                ),
            }
        }
        if pc != Piece::Pawn {
            self.enp_square = Bitboard::default();
        }

        // double pawn push
        if pc == Piece::Pawn {
            if self.player == Player::White {
                let attackable_left =
                    ((self.black_pawn.get() & !FILES[0].get()) >> 1) & to_bb.get() != 0;
                let attackable_right =
                    ((self.black_pawn.get() & !FILES[7].get()) << 1) & to_bb.get() != 0;
                if (to_sq as u8) - (from_sq as u8) == 16 && (attackable_left || attackable_right) {
                    self.enp_square = Bitboard::from(Square::from(from_sq as u8 + 8));
                } else {
                    self.enp_square = Bitboard::default();
                }
            } else {
                let attackable_left =
                    ((self.white_pawn.get() & !FILES[0].get()) >> 1) & to_bb.get() != 0;
                let attackable_right =
                    ((self.white_pawn.get() & !FILES[7].get()) << 1) & to_bb.get() != 0;
                if (from_sq as u8) - (to_sq as u8) == 16 && (attackable_left || attackable_right) {
                    self.enp_square = Bitboard::from(Square::from(from_sq as u8 - 8));
                } else {
                    self.enp_square = Bitboard::default();
                }
            }
        }
        // if current en passant square, add that shit
        self.hash.flip_enp(self.enp_square);

        // capture
        if capture != Piece::NoPiece {
            self.flip_piece(!self.player, capture, to_bb);
        }

        // promotion
        if promote != Piece::NoPiece {
            self.flip_piece(self.player, promote, to_bb);
        } else {
            self.flip_piece(self.player, pc, to_bb);
        }

        // moving from
        self.flip_piece(self.player, pc, from_bb);

        // short castle
        if pc == Piece::King && from_sq == Square::E1 && to_sq == Square::G1 {
            self.flip_piece(Player::White, Piece::Rook, Bitboard::from(Square::H1));
            self.flip_piece(Player::White, Piece::Rook, Bitboard::from(Square::F1));
        }
        if pc == Piece::King && from_sq == Square::E8 && to_sq == Square::G8 {
            self.flip_piece(Player::Black, Piece::Rook, Bitboard::from(Square::H8));
            self.flip_piece(Player::Black, Piece::Rook, Bitboard::from(Square::F8));
        }
        // long castle
        if pc == Piece::King && from_sq == Square::E1 && to_sq == Square::C1 {
            self.flip_piece(Player::White, Piece::Rook, Bitboard::from(Square::A1));
            self.flip_piece(Player::White, Piece::Rook, Bitboard::from(Square::D1));
        }
        if pc == Piece::King && from_sq == Square::E8 && to_sq == Square::C8 {
            self.flip_piece(Player::Black, Piece::Rook, Bitboard::from(Square::A8));
            self.flip_piece(Player::Black, Piece::Rook, Bitboard::from(Square::D8));
        }

        let wcastle = self.white_castle;
        let bcastle = self.black_castle;
        // king castling right
        if pc == Piece::King {
            if self.player.into() {
                self.black_castle.remove_both();
            } else {
                self.white_castle.remove_both();
            }
        }

        // rook castling right
        if (from_sq as u8 == Square::A1 as u8) || (to_sq as u8 == Square::A1 as u8) {
            self.white_castle.remove_long();
        }
        if (from_sq as u8 == Square::A8 as u8) || (to_sq as u8 == Square::A8 as u8) {
            self.black_castle.remove_long();
        }
        if (from_sq as u8 == Square::H1 as u8) || (to_sq as u8 == Square::H1 as u8) {
            self.white_castle.remove_short();
        }
        if (from_sq as u8 == Square::H8 as u8) || (to_sq as u8 == Square::H8 as u8) {
            self.black_castle.remove_short();
        }

        let wcastle2 = self.white_castle;
        let bcastle2 = self.black_castle;
        let wcdiff = u8::from(wcastle) ^ u8::from(wcastle2);
        let bcdiff = u8::from(bcastle) ^ u8::from(bcastle2);
        self.hash.flip_castle(Player::White, wcdiff);
        self.hash.flip_castle(Player::Black, bcdiff);

        self.player = !self.player;
        self.hash.flip_player();

        self
    }

    pub fn make_null(&mut self) -> &mut Self {
        // if current en passant square, remove that shit
        self.hash.flip_enp(self.enp_square);
        self.enp_square = Bitboard::default();

        self.player = !self.player;
        self.hash.flip_player();
        self
    }

    /// If the current en passant location is attackable by opponents pawn.
    fn is_enp_file(&self) -> bool {
        let attackable_left;
        let attackable_right;

        if self.player == Player::White {
            attackable_left =
                ((self.white_pawn.get() & !FILES[0].get()) << 7) & self.enp_square.get() != 0;
            attackable_right =
                ((self.white_pawn.get() & !FILES[7].get()) << 9) & self.enp_square.get() != 0;
        } else {
            attackable_left =
                ((self.black_pawn.get() & !FILES[0].get()) >> 9) & self.enp_square.get() != 0;
            attackable_right =
                ((self.black_pawn.get() & !FILES[7].get()) >> 7) & self.enp_square.get() != 0;
        }
        attackable_left || attackable_right
    }

    pub fn from_fen(inp: &str) -> Self {
        let mut splitted = inp.split_whitespace();
        let mut next = || {
            splitted
                .next()
                .expect("Input string should be splittable into (at least) 6 parts on whitespace.")
        };
        let (board_str, to_play, castle, en_passant, plies50, move_count) =
            (next(), next(), next(), next(), next(), next());
        Self::from_fen_parts(board_str, to_play, castle, en_passant, plies50, move_count)
    }

    pub fn from_fen_parts(
        board_str: &str,
        to_play: &str,
        castle: &str,
        en_passant: &str,
        plies50: &str,
        move_count: &str,
    ) -> Self {
        let mut board = Board::get_empty();

        // Board representation
        let mut board_str = board_str.chars();
        let mut row = 0;
        while row < 8 {
            let mut col = 0;
            while col < 8 {
                let pos = Bitboard::from(1u64 << (8 * (7 - row) + col));
                let next = board_str.next().unwrap();
                match next {
                    'P' => board.flip_piece(Player::White, Piece::Pawn, pos),
                    'N' => board.flip_piece(Player::White, Piece::Knight, pos),
                    'B' => board.flip_piece(Player::White, Piece::Bishop, pos),
                    'R' => board.flip_piece(Player::White, Piece::Rook, pos),
                    'Q' => board.flip_piece(Player::White, Piece::Queen, pos),
                    'K' => board.flip_piece(Player::White, Piece::King, pos),
                    'p' => board.flip_piece(Player::Black, Piece::Pawn, pos),
                    'n' => board.flip_piece(Player::Black, Piece::Knight, pos),
                    'b' => board.flip_piece(Player::Black, Piece::Bishop, pos),
                    'r' => board.flip_piece(Player::Black, Piece::Rook, pos),
                    'q' => board.flip_piece(Player::Black, Piece::Queen, pos),
                    'k' => board.flip_piece(Player::Black, Piece::King, pos),
                    '/' => continue,
                    _ => {
                        if next.is_ascii_digit() {
                            let skip = next.to_digit(10).unwrap();
                            col += skip - 1;
                        } else {
                            panic!("Invalid character in fen string");
                        }
                    }
                }
                col += 1;
            }
            row += 1;
        }

        // white or Black to play?
        match to_play {
            "w" => board.player = Player::White,
            "b" => board.player = Player::Black,
            _ => (),
        }

        // castling?
        for c in castle.chars() {
            match c {
                'k' => board.black_castle.add_short(),
                'q' => board.black_castle.add_long(),
                'K' => board.white_castle.add_short(),
                'Q' => board.white_castle.add_long(),
                '-' => (),
                _ => panic!("Invalid character in fen string"),
            }
        }

        // en passant
        let enp = Bitboard::from(en_passant);
        board.enp_square = enp;

        if !board.is_enp_file() {
            board.enp_square = Bitboard::from(0);
        }

        // 50-move clock
        let halfm = u16::from_str_radix(plies50, 10).unwrap();
        board.move50 = halfm;

        // move_count
        // skipped! :P

        board.regen_hash();
        board
    }

    pub fn to_fen(&self, buf: &mut impl Write) -> Result<(), fmt::Error> {
        use Piece::*;
        let mut hole_len = 0;
        for i in 0..64 {
            if i % 8 == 0 && i != 0 {
                // if hole_len > 0 {
                //     write!(buf, "{}", hole_len)?;
                //     hole_len = 0;
                // }
                buf.write_char('/')?;
            }
            let bb = Bitboard::from(Square::from(i)).swap_bytes();
            let is_white: bool = (self.white_combined & bb).into();
            let col_mask = !(32 * is_white as u8);
            let pc = self.get_piece(bb);
            let fmtpc = match pc {
                Pawn => 'p',
                Knight => 'n',
                Bishop => 'b',
                Rook => 'r',
                Queen => 'q',
                King => 'k',
                NoPiece => {
                    hole_len += 1;
                    '\0'
                }
            };
            if hole_len > 0 && (fmtpc != '\0' || i % 8 == 7) {
                write!(buf, "{}", hole_len)?;
                hole_len = 0;
            }
            if fmtpc != '\0' {
                write!(buf, "{}", (fmtpc as u8 & col_mask) as char)?;
            }
        }

        if self.player == Player::White {
            buf.write_str(" w ")?;
        } else {
            buf.write_str(" b ")?;
        }

        let castles = [
            (self.white_castle.has_short(), 'K'),
            (self.white_castle.has_long(), 'Q'),
            (self.black_castle.has_short(), 'k'),
            (self.black_castle.has_long(), 'q'),
        ];
        let mut has_castle = false;
        for (can, wr) in castles {
            if can {
                write!(buf, "{}", wr)?;
                has_castle = true;
            }
        }
        if !has_castle {
            buf.write_str("-")?;
        }
        buf.write_char(' ')?;

        if self.enp_square.0 != 0 {
            let sq = self.enp_square.to_sq();
            sq.write_str_lower(buf)?;
        } else {
            buf.write_char('-')?;
        }
        buf.write_char(' ')?;

        write!(buf, "{} ", self.move50)?;

        write!(buf, "{}", self.fmove)?;

        Ok(())
    }

    pub fn get_rooks<const OPPONENT: bool>(&self) -> Bitboard {
        let col = if OPPONENT { !self.player } else { self.player };

        match col {
            Player::White => self.white_rook,
            Player::Black => self.black_rook,
        }
    }
    pub fn get_pawns<const OPPONENT: bool>(&self) -> Bitboard {
        let col = if OPPONENT { !self.player } else { self.player };

        match col {
            Player::White => self.white_pawn,
            Player::Black => self.black_pawn,
        }
    }
    pub fn get_queens<const OPPONENT: bool>(&self) -> Bitboard {
        let col = if OPPONENT { !self.player } else { self.player };

        match col {
            Player::White => self.white_queen,
            Player::Black => self.black_queen,
        }
    }
    pub fn get_kings<const OPPONENT: bool>(&self) -> Bitboard {
        let col = if OPPONENT { !self.player } else { self.player };

        match col {
            Player::White => self.white_king,
            Player::Black => self.black_king,
        }
    }
    pub fn get_bishops<const OPPONENT: bool>(&self) -> Bitboard {
        let col = if OPPONENT { !self.player } else { self.player };

        match col {
            Player::White => self.white_bishop,
            Player::Black => self.black_bishop,
        }
    }
    pub fn get_knights<const OPPONENT: bool>(&self) -> Bitboard {
        let col = if OPPONENT { !self.player } else { self.player };

        match col {
            Player::White => self.white_knight,
            Player::Black => self.black_knight,
        }
    }
    pub fn get_combineds<const OPPONENT: bool>(&self) -> Bitboard {
        let col = if OPPONENT { !self.player } else { self.player };

        match col {
            Player::White => self.white_combined,
            Player::Black => self.black_combined,
        }
    }
    pub fn get_all(&self) -> Bitboard {
        self.white_combined | self.black_combined
    }

    pub fn regen_hash(&mut self) {
        self.hash = Zobrist::derive(self)
    }

    pub fn is_capture(&self, mov: Move) -> bool {
        let to_sq = mov.to_sq();
        let to_bb = Bitboard::from(to_sq);
        if self.get_piece(to_bb) != Piece::NoPiece {
            return true;
        }

        // because en passant sucks
        let fr_sq = mov.from_sq();
        let fr_bb = Bitboard::from(fr_sq);
        let fr_p = self.get_piece(fr_bb);
        if fr_p == Piece::Pawn {
            if (fr_sq as i32 - to_sq as i32) % 8 != 0 {
                return true;
            }
        }
        false
    }

    pub fn is_quiet(&self, mov: Move) -> bool {
        let to_sq = mov.to_sq();
        let to_bb = Bitboard::from(to_sq);
        if self.get_piece(to_bb) != Piece::NoPiece {
            return false;
        }

        // because en passant sucks
        let fr_sq = mov.from_sq();
        let fr_bb = Bitboard::from(fr_sq);
        let fr_p = self.get_piece(fr_bb);
        if fr_p == Piece::Pawn {
            if (fr_sq as i32 - to_sq as i32) % 8 != 0 {
                return false;
            }
        }
        true
    }
}

impl Display for Board {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut out = "".to_owned();

        for i in 0u64..64 {
            let pos = Bitboard::from((1u64 << i).swap_bytes());
            let piece = self.get_piece(pos);
            let mut add = match piece {
                Piece::NoPiece => ".",
                Piece::Pawn => "p",
                Piece::Knight => "n",
                Piece::Bishop => "b",
                Piece::Rook => "r",
                Piece::Queen => "q",
                Piece::King => "k",
            }
            .to_owned();

            if pos & self.white_combined != Bitboard::from(0) {
                add = add.to_uppercase();
            }
            out += &add;
            if i % 8 == 7 {
                out += "\n";
            }
        }
        f.write_str(&out)
    }
}

impl PartialEq for Board {
    fn eq(&self, other: &Board) -> bool {
        self.white_pawn == other.white_pawn
            && self.white_knight == other.white_knight
            && self.white_bishop == other.white_bishop
            && self.white_rook == other.white_rook
            && self.white_queen == other.white_queen
            && self.white_king == other.white_king
            && self.white_combined == other.white_combined
            && self.black_pawn == other.black_pawn
            && self.black_knight == other.black_knight
            && self.black_bishop == other.black_bishop
            && self.black_rook == other.black_rook
            && self.black_queen == other.black_queen
            && self.black_king == other.black_king
            && self.black_combined == other.black_combined
            && self.enp_square == other.enp_square
            && self.white_castle == other.white_castle
            && self.black_castle == other.black_castle
            && self.player == other.player
    }
}

impl Display for Square {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let rank: u8 = u8::from(*self) / 8;
        let file: u8 = u8::from(*self) % 8;

        let rstr = match file {
            0 => "A",
            1 => "B",
            2 => "C",
            3 => "D",
            4 => "E",
            5 => "F",
            6 => "G",
            7 => "H",
            _ => panic!("Invalid rank"),
        };
        f.write_str(&format!("{}{}", rstr, rank + 1))
    }
}

impl Default for Board {
    fn default() -> Self {
        let mut ret = Board {
            white_pawn: Bitboard::from(0xFF00),
            white_knight: Bitboard::from(0x42),
            white_bishop: Bitboard::from(0x24),
            white_rook: Bitboard::from(0x81),
            white_queen: Bitboard::from(0x08),
            white_king: Bitboard::from(0x10),
            white_combined: Bitboard::from(0xFFFF),
            black_pawn: Bitboard::from(0x00FF000000000000),
            black_knight: Bitboard::from(0x4200000000000000),
            black_bishop: Bitboard::from(0x2400000000000000),
            black_rook: Bitboard::from(0x8100000000000000),
            black_queen: Bitboard::from(0x0800000000000000),
            black_king: Bitboard::from(0x1000000000000000),
            black_combined: Bitboard::from(0xFFFF000000000000),
            white_castle: Castle::Both,
            black_castle: Castle::Both,
            enp_square: Bitboard::default(),
            player: Player::White,
            hash: Zobrist::default(),
            move50: 0,
            fmove: 1,
        };
        ret.hash = Zobrist::derive(&ret);
        ret
    }
}

impl Hash for Board {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_u64(self.hash.0);
    }
}

#[test]
pub fn to_from_fen_gives_same() {
    let mut mvl = DefaultMoveList::new();
    let mut board = Board::default();
}
