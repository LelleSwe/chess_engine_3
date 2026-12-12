use core::convert::Into;
use core::fmt::{Display, Write};
use core::iter::Iterator;
use core::mem::transmute;

use crate::board::{Board, Player};

const LSIZE: usize = 64;

// train shits
const SCALE: i32 = 400;
const QA: i32 = 255;
const QB: i32 = 64;

pub const CONST_NNUE: NNUE = unsafe { transmute(*include_bytes!(".././nets/288m_test3_64hl.bin")) };

#[repr(C)]

pub struct NNUE {
    pub input_weights: [Column; 768],
    pub input_bias: Column,
    pub output_weights: [i16; 2 * LSIZE],
    pub output_bias: i16,
}

fn screlu(x: i32) -> i32 {
    let r = x.max(0).min(QA);
    r * r
}

impl NNUE {
    pub fn compute_out(&self, stm: &Column, nstm: &Column) -> i32 {
        let mut ret = 0;

        for (&a, &b) in stm.inner.iter().zip(self.output_weights[..LSIZE].iter()) {
            ret += screlu(a as i32) * b as i32;
        }
        for (&a, &b) in nstm.inner.iter().zip(self.output_weights[LSIZE..].iter()) {
            ret += screlu(a as i32) * b as i32;
        }

        ret /= QA;
        ret += self.output_bias as i32;
        ret *= SCALE;
        ret /= QA * QB;

        ret
    }

    pub fn compute_in(&self, stm: &[i16; 768], nstm: &[i16; 768]) -> (Column, Column) {
        let mut stmout = Column::new(self);
        for (idx, &col) in stm.iter().enumerate() {
            if col == 1 {
                stmout.add(self, idx);
            }
        }

        let mut nstmout = Column::new(self);
        for (idx, &col) in nstm.iter().enumerate() {
            if col == 1 {
                nstmout.add(self, idx);
            }
        }

        (stmout, nstmout)
    }

    pub fn from_board(board: &Board) -> ([i16; 768], [i16; 768]) {
        let mut wbb = [
            board.white_pawn,
            board.white_knight,
            board.white_bishop,
            board.white_rook,
            board.white_queen,
            board.white_king,
        ];
        let mut bbb = [
            board.black_pawn,
            board.black_knight,
            board.black_bishop,
            board.black_rook,
            board.black_queen,
            board.black_king,
        ];

        // white persp
        let mut wout = [0; 768];
        for (i, &c) in wbb.iter().chain(bbb.iter()).enumerate() {
            for j in 0..64 {
                wout[i * 64 + j] = (c.0 >> j) as i16 & 1;
            }
        }
        bbb.iter_mut().for_each(|e| *e = e.swap_bytes());
        wbb.iter_mut().for_each(|e| *e = e.swap_bytes());
        // black persp
        let mut bout = [0; 768];
        for (i, &c) in bbb.iter().chain(wbb.iter()).enumerate() {
            for j in 0..64 {
                bout[i * 64 + j] = (c.0 >> j) as i16 & 1;
            }
        }
        if board.player == Player::White {
            (wout, bout)
        } else {
            (bout, wout)
        }
        // (wout, bout)
    }

    pub fn eval(&self, board: &Board) -> i32 {
        let a = Self::from_board(board);
        let b = self.compute_in(&a.0, &a.1);
        let c = self.compute_out(&b.0, &b.1);
        c
    }

    pub fn accum_update(&self, stm: &mut Column, nstm: &mut Column, old: &Board, new: &Board) {
        let wbb = [
            (old.white_pawn, new.white_pawn),
            (old.white_knight, new.white_knight),
            (old.white_bishop, new.white_bishop),
            (old.white_rook, new.white_rook),
            (old.white_queen, new.white_queen),
            (old.white_king, new.white_king),
        ];
        let bbb = [
            (old.black_pawn, new.black_pawn),
            (old.black_knight, new.black_knight),
            (old.black_bishop, new.black_bishop),
            (old.black_rook, new.black_rook),
            (old.black_queen, new.black_queen),
            (old.black_king, new.black_king),
        ];

        for (i, &(old, new)) in wbb.iter().chain(bbb.iter()).enumerate() {
            for diff in old ^ new {
                let widx = diff.bitscan_lsb() as usize;
                let bidx = diff.swap_bytes().bitscan_lsb() as usize;
                if (diff & new).into() {
                    stm.add(self, 64 * i + widx);
                    nstm.add(self, 64 * ((6 + i) % 12) + bidx);
                } else {
                    stm.sub(self, 64 * i + widx);
                    nstm.sub(self, 64 * ((6 + i) % 12) + bidx);
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
// LSIZE 32+ => 64
//       16 => 32
#[repr(C, align(64))]
// #[repr(C, align(32))]
// #[repr(C)]
pub struct Column {
    inner: [i16; LSIZE],
}

impl Column {
    pub fn new(nnue: &NNUE) -> Self {
        nnue.input_bias
    }

    pub fn add(&mut self, nnue: &NNUE, idx: usize) {
        self.inner
            .iter_mut()
            .zip(nnue.input_weights[idx].inner.iter())
            .for_each(|(a, b)| *a += *b)
    }

    pub fn sub(&mut self, nnue: &NNUE, idx: usize) {
        self.inner
            .iter_mut()
            .zip(nnue.input_weights[idx].inner.iter())
            .for_each(|(a, b)| *a -= *b)
    }
}

impl Display for Column {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let len = self.inner.len();
        for (i, c) in self.inner.iter().enumerate() {
            Display::fmt(c, f)?;
            if i != len - 1 {
                f.write_char(' ')?;
            }
        }
        Ok(())
    }
}

impl Display for NNUE {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("feature weights:\n")?;
        for w in &self.input_weights {
            Display::fmt(w, f)?;
            f.write_char('\n')?;
        }

        f.write_str("feature bias:\n")?;
        Display::fmt(&self.input_bias, f)?;
        f.write_char('\n')?;

        f.write_str("output weights:\n")?;
        let len = self.output_weights.len();
        for (i, c) in self.output_weights.iter().enumerate() {
            Display::fmt(c, f)?;
            if i != len - 1 {
                f.write_char(' ')?;
            }
        }
        f.write_char('\n')?;

        f.write_str("output bias:\n")?;
        Display::fmt(&self.output_bias, f)
    }
}
