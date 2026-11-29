use core::prelude::v1::bench;

#[cfg(test)]
use crate::{
    board::{Board, Player::*, Square::*},
    movegen::{DefaultMoveGen, MoveGen},
    moves::{DefaultMoveList, MoveList},
};

extern crate test;

#[cfg(test)]
use test::{Bencher, black_box};

#[bench]
pub fn bench_movegen(b: &mut Bencher) {
    let board = Board::from_fen("r3kb1r/ppp1pppp/2n2n2/q7/3N4/5N2/PPPP1PPP/R1BQ1K1R w kq - 5 9");
    let mg = DefaultMoveGen::new(&board);

    b.iter(|| {
        let mut move_list = DefaultMoveList::new();
        black_box(mg.generate_moves(&board, &mut move_list));
    });
}

#[bench]
pub fn bench_pin_idea(b: &mut Bencher) {
    let board = Board::from_fen("7k/3r4/3N4/3K3r/2R5/1q1B1P2/q7/3r3b w - - 0 1");

    b.iter(|| {
        black_box(DefaultMoveGen::pin_idea(&board, D5, White));
    });
}
