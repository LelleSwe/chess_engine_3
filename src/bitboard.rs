use crate::board::Square;
use core::ops::{Deref, DerefMut, Shl, ShlAssign, Shr, ShrAssign};
use std::{
    fmt::Display,
    ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, Not},
};

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
pub struct Bitboard(pub u64);

impl Bitboard {
    pub const fn bitscan_lsb(&self) -> u32 {
        match self.0 == 0 {
            true => 64,
            false => self.0.trailing_zeros(),
        }
    }

    #[inline(always)]
    pub const fn popcnt(&self) -> u32 {
        self.0.count_ones()
    }

    pub const fn get(&self) -> u64 {
        self.0
    }

    pub const fn full() -> Self {
        Bitboard(0xFFFFFFFFFFFFFFFFu64)
    }

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn is_empty(&self) -> bool {
        self.0 == 0
    }

    pub const fn last(&self) -> Self {
        Bitboard(self.0 & self.0.wrapping_neg())
    }

    pub const fn file_extend(&self) -> Self {
        let mut lo = self.0;
        let mut hi = self.0;
        lo |= lo >> 8;
        hi |= hi << 8;
        lo |= lo >> 16;
        hi |= hi << 16;
        lo |= lo >> 32;
        hi |= hi << 32;
        Self(hi | lo)
    }

    pub const fn swap_bytes(&self) -> Self {
        Self(self.0.swap_bytes())
    }

    pub const fn to_sq(&self) -> Square {
        Square::from(self.bitscan_lsb() as u8)
    }
}

const impl BitAnd for Bitboard {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self::Output {
        Bitboard::from(self.0 & rhs.0)
    }
}

const impl BitOr for Bitboard {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self::Output {
        Bitboard::from(self.0 | rhs.0)
    }
}

const impl BitXor for Bitboard {
    type Output = Self;
    fn bitxor(self, rhs: Self) -> Self::Output {
        Bitboard::from(self.0 ^ rhs.0)
    }
}

const impl Not for Bitboard {
    type Output = Self;
    fn not(self) -> Self::Output {
        Bitboard::from(!self.0)
    }
}

const impl BitXorAssign for Bitboard {
    fn bitxor_assign(&mut self, rhs: Self) {
        self.0 ^= rhs.0;
    }
}

const impl BitAndAssign for Bitboard {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

const impl BitOrAssign for Bitboard {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

const impl From<u64> for Bitboard {
    fn from(value: u64) -> Self {
        Self(value)
    }
}

impl From<&u64> for Bitboard {
    fn from(value: &u64) -> Self {
        Self(*value)
    }
}

impl From<Bitboard> for u64 {
    fn from(value: Bitboard) -> Self {
        value.0
    }
}

impl From<&Bitboard> for u64 {
    fn from(value: &Bitboard) -> Self {
        value.0
    }
}

const impl From<Square> for Bitboard {
    fn from(value: Square) -> Self {
        Bitboard::from(1u64 << value as u64)
    }
}

impl From<&str> for Bitboard {
    fn from(value: &str) -> Self {
        let value = value.to_lowercase();
        if value == "-" {
            return Bitboard::from(0);
        }

        let mut file: u64 = value.chars().nth(0).unwrap().into();
        let mut rank: u64 = value.chars().nth(1).unwrap().into();

        file -= u64::from('a');
        rank -= u64::from('1');

        Bitboard::from(1u64 << (8 * rank + file))
    }
}

impl Display for Bitboard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for i in 0..64 {
            let posa: Bitboard = Square::from(i).into();
            let pos = posa.0.swap_bytes();

            write!(
                f,
                "{}",
                match pos & Into::<u64>::into(*self) == 0 {
                    true => '.',
                    false => 'P',
                }
            )?;

            if i % 8 == 7 {
                write!(f, "\n")?;
            }
        }
        Ok(())
    }
}

const impl Deref for Bitboard {
    type Target = u64;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
const impl DerefMut for Bitboard {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

const impl Default for Bitboard {
    fn default() -> Self {
        Bitboard::from(0)
    }
}

const impl From<Bitboard> for bool {
    fn from(value: Bitboard) -> Self {
        value.0 != 0
    }
}

const impl Shl<u64> for Bitboard {
    type Output = Self;
    fn shl(self, rhs: u64) -> Self::Output {
        Self(self.0 << rhs)
    }
}
const impl ShlAssign<u64> for Bitboard {
    fn shl_assign(&mut self, rhs: u64) {
        self.0 <<= rhs
    }
}
const impl Shr<u64> for Bitboard {
    type Output = Self;
    fn shr(self, rhs: u64) -> Self::Output {
        Self(self.0 >> rhs)
    }
}
const impl ShrAssign<u64> for Bitboard {
    fn shr_assign(&mut self, rhs: u64) {
        self.0 >>= rhs
    }
}

#[derive(Clone, Copy)]
pub struct BitboardIter(u64);

impl Iterator for BitboardIter {
    type Item = Bitboard;
    fn next(&mut self) -> Option<Self::Item> {
        if self.0 == 0 {
            return None;
        }

        let old = self.0;
        let new = old & (old - 1);
        self.0 = new;
        Some(Bitboard(old ^ new))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (
            self.0.count_ones() as usize,
            Some(self.0.count_ones() as usize),
        )
    }
}

impl IntoIterator for Bitboard {
    type Item = Bitboard;
    type IntoIter = BitboardIter;
    fn into_iter(self) -> Self::IntoIter {
        BitboardIter(self.0)
    }
}
