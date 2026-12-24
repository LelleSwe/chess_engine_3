#![feature(
    const_cmp,
    const_trait_impl,
    const_convert,
    const_default,
    const_ops,
    derive_const,
    test,
    random,
    portable_simd,
    hint_prefetch,
    iter_array_chunks
)]
#![cfg_attr(target_has_atomic = "128", feature(integer_atomics))]
#![cfg_attr(not(target_has_atomic = "128"), feature(sync_unsafe_cell))]

use crate::uci::uci;

pub mod arrayvec;
pub mod bench;
pub mod bitboard;
pub mod board;
pub mod engine;
pub mod eval;
pub mod move_ordering;
pub mod movegen;
pub mod moves;
pub mod nnue;
pub mod search;
pub mod timestat;
pub mod transtable;
pub mod uci;
pub mod zobrist;
// selfgen shit
pub mod selfgen;
pub mod viriformat;

pub mod benches;
pub mod tests;
fn main() {
    uci();
}
