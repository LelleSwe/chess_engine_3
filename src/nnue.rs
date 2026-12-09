use core::convert::Into;
use core::fmt::{Display, Write};
use core::iter::Iterator;
use core::mem::transmute;
use core::slice;
use std::error::Error;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read};
#[cfg(not(windows))]
use std::os::fd::AsRawFd;

const LSIZE: usize = 32;

// train shits
const SCALE: i32 = 400;
const QA: i32 = 255;
const QB: i32 = 64;

pub const NNUE_PATH: &str = ".././nets/128m_16hl.bin";
#[cfg(feature = "embed_nnue")]
pub const CONST_NNUE: NNUE = unsafe { transmute(*include_bytes!(".././nets/32m_test2_32hl.bin")) };

#[repr(C)]

pub struct NNUE {
    pub input_weights: [Column; 768],
    pub input_bias: Column,
    pub output_weights: [i16; 2 * LSIZE],
    pub output_bias: i16,
    // alignment stuff, for completion
    // __unused: [u8; PADDING],
}
const PADDING: usize = (size_of::<[i16; 2 * LSIZE]>() + size_of::<i16>()).wrapping_neg() % (LSIZE);
const NNUE_SIZE: usize = size_of::<NNUE>();

fn screlu(x: i32) -> i32 {
    let r = x.max(0).min(QA);
    r * r
}

impl NNUE {
    // well an truly utterly unecessary, but I really wanted to :P
    #[cfg(not(feature = "embed_nnue"))]
    pub fn new_mmap(path: &str) -> Result<&'static Self, Box<dyn Error>> {
        unsafe {
            let file = File::open(path)?;
            let fd = file.as_raw_fd();
            let mut stat = stat::default();
            let okay = fstat(fd, &mut stat as *mut stat);
            if okay == -1 {
                return Err(Box::new(io::Error::new(ErrorKind::Other, "fstat failed")));
            }
            if stat.st_size as usize + PADDING != NNUE_SIZE {
                let sizes = format!(
                    "nnue size invalid, got {} expected {}",
                    stat.st_size as usize + PADDING,
                    NNUE_SIZE
                );
                return Err(Box::new(io::Error::new(ErrorKind::Other, sizes)));
            }
            let mem = mmap(
                std::ptr::null_mut(),
                NNUE_SIZE,
                PROT_READ,
                MAP_SHARED,
                fd,
                0,
            );
            let data: &[u8; NNUE_SIZE] = slice::from_raw_parts(mem, NNUE_SIZE).try_into()?;
            Ok(transmute::<&[u8; NNUE_SIZE], &NNUE>(data))
        }
    }

    #[cfg(not(feature = "embed_nnue"))]
    pub fn new(path: &str) -> Result<&'static Self, Box<dyn Error>> {
        let file = fs::read(path)?;
        let len = file.len() + PADDING;
        let mem = file.leak().as_ptr();
        // eprintln!("len? {} needed? {}", len, NNUE_SIZE);

        unsafe {
            let data: &[u8; NNUE_SIZE] = slice::from_raw_parts(mem, len).try_into()?;
            Ok(transmute::<&[u8; NNUE_SIZE], &NNUE>(data))
        }
    }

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

// for efficient NNUE loading
unsafe extern "C" {
    pub fn fstat(fd: i32, stat: *mut stat) -> i32;
    pub fn mmap(
        addr: *mut u8,
        length: usize,
        prot: i32,
        flags: i32,
        fd: i32,
        offset: off_t,
    ) -> *const u8;
}
#[allow(unused, non_camel_case_types)]
mod wawawaw {
    pub const PROT_READ: i32 = 1;
    pub const PROT_WRITE: i32 = 2;
    pub const MAP_PRIVATE: i32 = 0x02;
    pub const MAP_ANONYMOUS: i32 = 0x20;
    pub const MAP_SHARED: i32 = 0x01;
    pub type dev_t = u64;
    pub type ino_t = u64;
    pub type nlink_t = u64;
    pub type mode_t = u32;
    pub type uid_t = u32;
    pub type gid_t = u32;
    pub type c_int = i32;
    pub type off_t = i64;
    pub type blkcnt_t = i64;
    pub type time_t = i64;
    pub type blksize_t = i64;
}
use wawawaw::*;

use crate::board::{Board, Player};
#[repr(C)]
#[derive(Default, Debug)]
#[allow(unused, non_camel_case_types)]
pub struct stat {
    pub st_dev: dev_t,
    pub st_ino: ino_t,
    pub st_nlink: nlink_t,
    pub st_mode: mode_t,
    pub st_uid: uid_t,
    pub st_gid: gid_t,
    __pad0: c_int,
    pub st_rdev: dev_t,
    pub st_size: off_t,
    pub st_blksize: blksize_t,
    pub st_blocks: blkcnt_t,
    pub st_atime: time_t,
    pub st_atime_nsec: i64,
    pub st_mtime: time_t,
    pub st_mtime_nsec: i64,
    pub st_ctime: time_t,
    pub st_ctime_nsec: i64,
    __unused: [i64; 3],
}
