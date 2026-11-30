use core::prelude::v1::bench;

use crate::{board::Player, moves::Move};
#[cfg(test)]
use crate::{
    board::{Board, Player::*, Square::*},
    movegen::MoveGen,
    moves::{DefaultMoveList, MoveList},
};

extern crate test;

#[cfg(test)]
use test::{Bencher, black_box};

#[bench]
pub fn bench_movegen(b: &mut Bencher) {
    let board = Board::from_fen("r3kb1r/ppp1pppp/2n2n2/q7/3N4/5N2/PPPP1PPP/R1BQ1K1R w kq - 5 9");
    let mg = MoveGen::new(&board);

    b.iter(|| {
        let mut move_list = DefaultMoveList::new();
        black_box(mg.generate_moves(&board, &mut move_list));
    });
}

#[bench]
pub fn bench_pin_idea(b: &mut Bencher) {
    let board = Board::from_fen("7k/3r4/3N4/3K3r/2R5/1q1B1P2/q7/3r3b w - - 0 1");

    b.iter(|| {
        black_box(MoveGen::pin_idea(&board, D5, White));
    });
}

/// 46.98 ns/iter (+/- 1.63)
#[bench]
pub fn bench_pawn_gen(b: &mut Bencher) {
    let board =
        Board::from_fen("2p4k/2P1pppK/1p1p1P2/1pPpP3/1PPP1P2/P2pP3/1pPP1PP1/1pp5 w - - 0 1");
    let mg = MoveGen::new(&board);

    b.iter(|| {
        let mut move_list = DefaultMoveList::new();
        black_box(mg.pawn_moves::<_, false>(&board, &mut move_list));
    });
}

/// 52.89 ns/iter (+/- 2.27)
#[bench]
pub fn bench_pawn_gen2(b: &mut Bencher) {
    let board =
        Board::from_fen("2p4k/2P1pppK/1p1p1P2/1pPpP3/1PPP1P2/P2pP3/1pPP1PP1/1pp5 w - - 0 1");
    let mg = MoveGen::new(&board);

    b.iter(|| {
        let mut move_list = DefaultMoveList::new();
        black_box(mg.pawn_quiets::<_, false>(&board, &mut move_list));
        black_box(mg.pawn_captures::<_, false>(&board, &mut move_list));
    });
}

#[bench]
pub fn bench_see_thing(b: &mut Bencher) {
    use crate::board::Square::*;
    let board = Board::from_fen("7b/8/1QQQ1P2/7n/7k/5r2/5r2/K7 b - - 0 1");
    let mov = Move::new(H5, F6);
    let white_pin = MoveGen::pin_idea(&board, board.white_king.into(), Player::White);
    let black_pin = MoveGen::pin_idea(&board, board.black_king.into(), Player::Black);
    let wb_pin = (white_pin, black_pin);

    b.iter(|| {
        black_box(MoveGen::see(&board, wb_pin, mov));
    });
}

#[bench]
pub fn bench_see_thing2(b: &mut Bencher) {
    use crate::board::Square::*;
    let board = Board::from_fen("7b/8/1QQQ1P2/7n/7k/5r2/5r2/K7 b - - 0 1");
    let mov = Move::new(H5, F6);
    let white_pin = MoveGen::pin_idea(&board, board.white_king.into(), Player::White);
    let black_pin = MoveGen::pin_idea(&board, board.black_king.into(), Player::Black);
    let wb_pin = (white_pin, black_pin);

    b.iter(|| {
        black_box(MoveGen::see_threshold(&board, wb_pin, mov, 0));
    });
}
