use core::prelude::v1::bench;

#[cfg(test)]
use crate::{board::Board, moves::Move};

extern crate test;

#[cfg(test)]
use test::{Bencher, black_box};

#[bench]
pub fn bench_double_pawn_move(b: &mut Bencher) {
    use crate::board::Square::*;
    let mov = Move::new(E2, E4);

    b.iter(|| {
        let mut board = Board::default();

        black_box(board.make_move(mov));
    });
}
#[bench]
pub fn bench_pawn_move(b: &mut Bencher) {
    use crate::board::Square::*;
    let mov = Move::new(E2, E3);

    b.iter(|| {
        let mut board = Board::default();

        black_box(board.make_move(mov));
    });
}
