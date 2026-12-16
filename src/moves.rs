use core::{
    fmt::{Debug, Display, Write},
    iter::Iterator,
    ops::Index,
};

use crate::{
    arrayvec::ArrayVec,
    bitboard::Bitboard,
    board::{Piece, Square},
};

// 6 bit from,
// 6 bit to,
// 2 bit promote,
// 1 bit if promote
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Move(u16);

impl Move {
    pub fn new(from: Square, to: Square) -> Self {
        Self(((to as u16) << 6) | (from as u16))
    }
    pub fn newp(from: Square, to: Square, promote: Piece) -> Self {
        if promote != Piece::NoPiece {
            Self(((to as u16) << 6) | (from as u16) | ((promote as u16 - 1) << 12) | (1 << 14))
        } else {
            Self::new(from, to)
        }
    }

    pub fn from_sq(&self) -> Square {
        Square::from((self.0 & 0b111111) as u8)
    }
    pub fn to_sq(&self) -> Square {
        Square::from(((self.0 >> 6) & 0b111111) as u8)
    }

    pub fn promotion(&self) -> Piece {
        if self.0 >> 14 == 0 {
            Piece::NoPiece
        } else {
            Piece::from(((self.0 >> 12) as u8 & 0b11) + 1)
        }
    }

    pub fn null() -> Self {
        Self(0)
    }

    pub fn is_null(&self) -> bool {
        self.0 == 0
    }
}

impl Display for Move {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0 == 0 {
            return f.write_str("0000");
        }
        let from = self.from_sq();
        let to = self.to_sq();

        let prom = self.promotion().format_short();
        from.write_str_lower(f)?;
        to.write_str_lower(f)?;
        write!(f, "{}", prom)
    }
}

impl From<&str> for Move {
    fn from(value: &str) -> Self {
        assert!(value.len() >= 4);
        if value == "0000" {
            return Move::null();
        }
        let value = value.to_lowercase();
        let mut it = value.chars();
        let ffile = it.next().unwrap();
        let frank = it.next().unwrap();
        let tfile = it.next().unwrap();
        let trank = it.next().unwrap();
        let prom = match it.next() {
            Some(s) => match s {
                'r' => Piece::Rook,
                'R' => Piece::Rook,
                'k' => Piece::King,
                'K' => Piece::King,
                'q' => Piece::Queen,
                'Q' => Piece::Queen,
                'n' => Piece::Knight,
                'N' => Piece::Knight,
                'b' => Piece::Bishop,
                'B' => Piece::Bishop,
                'p' => Piece::Pawn,
                'P' => Piece::Pawn,
                _ => Piece::NoPiece,
            },
            None => Piece::NoPiece,
        };

        let from = Square::from(
            (8 * (u64::from(frank) - u64::from('1')) + (u64::from(ffile) - u64::from('a'))) as u8,
        );
        let to = Square::from(
            (8 * (u64::from(trank) - u64::from('1')) + (u64::from(tfile) - u64::from('a'))) as u8,
        );

        Self::newp(from, to, prom)
    }
}

pub trait MoveList {
    fn get(&self, idx: usize) -> Move;
    fn push(&mut self, elem: Move);
    fn pop(&mut self) -> Move;
    fn last(&self) -> Move;
    fn drop(&mut self);
    fn len(&self) -> usize;
}

#[derive(Debug, PartialEq, Eq)]
pub struct DefaultMoveList {
    pub arr: ArrayVec<Move, 256>,
}

impl MoveList for DefaultMoveList {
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

impl DefaultMoveList {
    pub fn iter(&self) -> DefaultMoveListIter<'_> {
        DefaultMoveListIter {
            data: self,
            index: 0,
        }
    }

    pub fn sort_unstable(&mut self) {
        self.arr.sort_unstable();
    }

    pub fn to_targets(&self) -> Bitboard {
        let mut bb = Bitboard(0);
        for mov in self.iter() {
            bb |= mov.to_sq().into();
        }
        bb
    }

    pub fn new() -> Self {
        Self {
            arr: ArrayVec::new(),
        }
    }

    pub fn contains(&self, mov: Move) -> bool {
        self.iter().any(|&e| e == mov)
    }
}

pub struct DefaultMoveListIter<'a> {
    data: &'a DefaultMoveList,
    index: usize,
}

impl<'a> Iterator for DefaultMoveListIter<'a> {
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

impl Index<usize> for DefaultMoveList {
    type Output = Move;

    fn index(&self, idx: usize) -> &Move {
        &self.arr[idx]
    }
}

impl Display for DefaultMoveList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut ret = String::new();
        for i in 0..self.len() {
            if i == self.len() - 1 {
                ret += &format!("{}", self.get(i));
            } else {
                ret += &format!("{}, ", self.get(i));
            }
        }
        f.write_str(&ret)
    }
}

impl Debug for Move {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Display::fmt(&self, f)
    }
}
