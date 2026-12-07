use std::{
    hash::{BuildHasher, Hasher},
    ops::{BitXor, BitXorAssign, Shl},
};

use crate::{
    bitboard::Bitboard,
    board::{
        Board,
        Piece::{self, *},
        Player,
    },
};

#[inline]
const fn rotl(x: u64, k: isize) -> u64 {
    (x << k) | (x >> (64 - k))
}

pub const fn next(s: &mut [u64; 2]) -> u64 {
    let s0 = s[0];
    let mut s1 = s[1];
    let res = s0.wrapping_add(s1);
    s1 ^= s0;
    s[0] = rotl(s0, 24) ^ s1 ^ (s1 << 16);
    s[1] = rotl(s1, 37);

    res
}

const fn znext(s: &mut [u64; 2]) -> Zobrist {
    // Zobrist((next(s) as u128).shl(64) | next(s) as u128)
    Zobrist(next(s))
}

struct ZobristLookup {
    pub pieces: [[[Zobrist; 64]; 6]; 2],
    pub enp_file: [Zobrist; 8],
    pub castling: [[Zobrist; 4]; 2],
    pub to_play: Zobrist,
}

impl ZobristLookup {
    pub const fn default() -> Self {
        Self {
            pieces: [[[Zobrist::default(); 64]; 6]; 2],
            enp_file: [Zobrist::default(); 8],
            castling: [[Zobrist::default(); 4]; 2],
            to_play: Zobrist::default(),
        }
    }
}

const ZOBRIST_LOOKUP: ZobristLookup = {
    let mut s = [1240529072523573827, 3483505982543541839];
    let mut ret = ZobristLookup::default();
    let mut pss = 0;
    while pss < 2 {
        let mut ps = 0;
        while ps < 6 {
            let mut p = 0;
            while p < 64 {
                ret.pieces[pss][ps][p] = znext(&mut s);

                p += 1;
            }

            ps += 1;
        }

        pss += 1;
    }

    let mut e = 0;
    while e < 8 {
        ret.enp_file[e] = znext(&mut s);

        e += 1;
    }

    let mut cs = 0;
    while cs < 2 {
        ret.castling[cs][0] = Zobrist::default();
        ret.castling[cs][1] = znext(&mut s);
        ret.castling[cs][2] = znext(&mut s);
        ret.castling[cs][3] = ret.castling[cs][1] ^ ret.castling[cs][2];

        cs += 1;
    }

    ret.to_play = znext(&mut s);

    ret
};

#[derive(Debug, Clone, Copy, Hash)]
#[derive_const(PartialEq, Eq, Default)]
pub struct Zobrist(pub u64);

const impl BitXor for Zobrist {
    type Output = Self;
    fn bitxor(self, rhs: Self) -> Self::Output {
        Self(self.0 ^ rhs.0)
    }
}

const impl BitXorAssign for Zobrist {
    fn bitxor_assign(&mut self, rhs: Self) {
        self.0 ^= rhs.0
    }
}

impl Zobrist {
    pub fn derive(board: &Board) -> Self {
        let mut state = Zobrist::default();

        if board.enp_square.0 != 0 {
            state ^= ZOBRIST_LOOKUP.enp_file[(board.enp_square.bitscan_lsb() % 8) as usize];
        }

        // white pieces
        for b in board.white_pawn {
            let idx = b.bitscan_lsb();
            state ^= ZOBRIST_LOOKUP.pieces[0][u8::from(Pawn) as usize - 1][idx as usize];
        }
        for b in board.white_bishop {
            let idx = b.bitscan_lsb();
            state ^= ZOBRIST_LOOKUP.pieces[0][u8::from(Bishop) as usize - 1][idx as usize];
        }
        for b in board.white_rook {
            let idx = b.bitscan_lsb();
            state ^= ZOBRIST_LOOKUP.pieces[0][u8::from(Rook) as usize - 1][idx as usize];
        }
        for b in board.white_king {
            let idx = b.bitscan_lsb();
            state ^= ZOBRIST_LOOKUP.pieces[0][u8::from(King) as usize - 1][idx as usize];
        }
        for b in board.white_knight {
            let idx = b.bitscan_lsb();
            state ^= ZOBRIST_LOOKUP.pieces[0][u8::from(Knight) as usize - 1][idx as usize];
        }
        for b in board.white_queen {
            let idx = b.bitscan_lsb();
            state ^= ZOBRIST_LOOKUP.pieces[0][u8::from(Queen) as usize - 1][idx as usize];
        }

        // black pieces
        for b in board.black_pawn {
            let idx = b.bitscan_lsb();
            state ^= ZOBRIST_LOOKUP.pieces[1][u8::from(Pawn) as usize - 1][idx as usize];
        }
        for b in board.black_bishop {
            let idx = b.bitscan_lsb();
            state ^= ZOBRIST_LOOKUP.pieces[1][u8::from(Bishop) as usize - 1][idx as usize];
        }
        for b in board.black_rook {
            let idx = b.bitscan_lsb();
            state ^= ZOBRIST_LOOKUP.pieces[1][u8::from(Rook) as usize - 1][idx as usize];
        }
        for b in board.black_king {
            let idx = b.bitscan_lsb();
            state ^= ZOBRIST_LOOKUP.pieces[1][u8::from(King) as usize - 1][idx as usize];
        }
        for b in board.black_knight {
            let idx = b.bitscan_lsb();
            state ^= ZOBRIST_LOOKUP.pieces[1][u8::from(Knight) as usize - 1][idx as usize];
        }
        for b in board.black_queen {
            let idx = b.bitscan_lsb();
            state ^= ZOBRIST_LOOKUP.pieces[1][u8::from(Queen) as usize - 1][idx as usize];
        }

        // castling
        state ^= ZOBRIST_LOOKUP.castling[0][u8::from(board.white_castle) as usize];
        state ^= ZOBRIST_LOOKUP.castling[1][u8::from(board.black_castle) as usize];

        // player
        if board.player == Player::Black {
            state ^= ZOBRIST_LOOKUP.to_play;
        }

        state
    }

    pub fn flip_piece(&mut self, col: Player, pc: Piece, pos: Bitboard) {
        let pck: u8 = pc.into();
        let idx = pos.bitscan_lsb() as usize;
        let off = if col.into() { 1 } else { 0 };
        *self ^= ZOBRIST_LOOKUP.pieces[off][pck as usize - 1][idx];
    }

    pub fn flip_player(&mut self) {
        *self ^= ZOBRIST_LOOKUP.to_play;
    }

    pub fn flip_castle(&mut self, col: Player, kind: u8) {
        let off = if col.into() { 1 } else { 0 };
        if kind != 0 {
            *self ^= ZOBRIST_LOOKUP.castling[off][kind as usize];
        }
    }

    pub fn flip_enp(&mut self, piece: Bitboard) {
        if piece.0 != 0 {
            *self ^= ZOBRIST_LOOKUP.enp_file[piece.bitscan_lsb() as usize % 8];
        }
    }
}

pub struct IdHash(u64);

impl Hasher for IdHash {
    fn finish(&self) -> u64 {
        self.0 as u64
    }

    fn write(&mut self, bytes: &[u8]) {
        unimplemented!()
    }

    fn write_u64(&mut self, i: u64) {
        self.0 = i
    }

    // fn write_u128(&mut self, i: u128) {
    //     self.0 = i
    // }
}

impl IdHash {
    pub fn new() -> Self {
        Self(0)
    }
}

impl BuildHasher for IdHash {
    type Hasher = IdHash;

    fn build_hasher(&self) -> Self::Hasher {
        IdHash::new()
    }
}
