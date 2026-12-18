use core::prelude::v1::bench;

use crate::movegen::HYPQUINMASKS;
#[cfg(test)]
use crate::{
    bitboard::Bitboard,
    board::{
        Board,
        Player::{self, *},
        Square::*,
    },
    movegen::MoveGen,
    moves::{DefaultMoveList, Move},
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
pub fn bench_see_thing2(b: &mut Bencher) {
    use crate::board::Square::*;
    let board = Board::from_fen("7b/8/1QQQ1P2/7n/7k/5r2/5r2/K7 b - - 0 1");
    let mov = Move::new(H5, F6);
    let white_pin = MoveGen::pin_idea(&board, board.white[5].into(), Player::White);
    let black_pin = MoveGen::pin_idea(&board, board.black[5].into(), Player::Black);
    let wb_pin = (white_pin, black_pin);

    b.iter(|| {
        black_box(MoveGen::see_threshold(&board, wb_pin, mov, 0));
    });
}

#[bench]
pub fn bench_queen_hyperbola1(b: &mut Bencher) {
    use crate::board::Square::*;
    let sq = E5;
    let bb = sq.to_bb();
    let occ = Bitboard::empty();
    let masks = HYPQUINMASKS[sq as usize];
    let diagmask = masks.diagonal;
    let antimask = masks.anti_diagonal;
    let rankmask = masks.rank;
    let filemask = masks.file;

    b.iter(|| {
        black_box({
            let goto_diag = MoveGen::hyperbola_quintessence(occ, bb, diagmask);
            let goto_anti = MoveGen::hyperbola_quintessence(occ, bb, antimask);
            let goto_file = MoveGen::hyperbola_quintessence(occ, bb, filemask);
            let goto_rank = MoveGen::hyperbola_quintessence_rank(occ, bb, rankmask);
            let goto_comb = goto_anti | goto_diag | goto_file | goto_rank;
            black_box(goto_comb);
        });
    });
}

#[bench]
pub fn bench_queen_hyperbola2(b: &mut Bencher) {
    use crate::board::Square::*;
    let sq = E5;
    let bb = sq.to_bb();
    let occ = Bitboard::empty();
    let masks = HYPQUINMASKS[sq as usize];
    let diagmask = masks.diagonal;
    let antimask = masks.anti_diagonal;
    let rankmask = masks.rank;
    let filemask = masks.file;

    b.iter(|| {
        black_box({
            let (ropm, rs) = MoveGen::pre_hyprank(occ, bb, rankmask);
            let mut goto_comb_rf =
                MoveGen::hyperbola2([occ, ropm.0], [bb, ropm.1], [filemask, ropm.2]);
            goto_comb_rf[1] = MoveGen::post_hyprank(goto_comb_rf[1], rs);
            let goto_comb_rf = goto_comb_rf.into_iter().reduce(|a, b| a | b).unwrap();
            let goto_comb_ad = MoveGen::hyperbola2([occ, occ], [bb, bb], [diagmask, antimask])
                .into_iter()
                .reduce(|a, b| a | b)
                .unwrap();

            let goto_comb = goto_comb_ad | goto_comb_rf;
            black_box(goto_comb);
        });
    });
}

#[bench]
pub fn bench_queen_hyperbola4(b: &mut Bencher) {
    use crate::board::Square::*;
    let sq = E5;
    let bb = sq.to_bb();
    let occ = Bitboard::empty();
    let masks = HYPQUINMASKS[sq as usize];
    let diagmask = masks.diagonal;
    let antimask = masks.anti_diagonal;
    let rankmask = masks.rank;
    let filemask = masks.file;

    b.iter(|| {
        black_box({
            let (ropm, rs) = MoveGen::pre_hyprank(occ, bb, rankmask);
            let mut goto_comb = MoveGen::hyperbola4(
                [occ, occ, occ, ropm.0],
                [bb, bb, bb, ropm.1],
                [diagmask, antimask, filemask, ropm.2],
            );
            goto_comb[3] = MoveGen::post_hyprank(goto_comb[3], rs);
            let goto_comb = goto_comb.into_iter().reduce(|a, b| a | b).unwrap();
            black_box(goto_comb);
        });
    });
}

/// this is for some reason significantly faster than hyperbola2 in bench,
/// but tested in real perft and there was no difference
#[bench]
pub fn bench_bishop_hyperbola1(b: &mut Bencher) {
    use crate::board::Square::*;
    let sq = E5;
    let bb = sq.to_bb();
    let occ = Bitboard::empty();
    let masks = HYPQUINMASKS[sq as usize];
    let diagmask = masks.diagonal;
    let antimask = masks.anti_diagonal;

    b.iter(|| {
        black_box({
            let goto_diag = MoveGen::hyperbola_quintessence(occ, bb, diagmask);
            let goto_anti = MoveGen::hyperbola_quintessence(occ, bb, antimask);
            let goto_comb = goto_anti | goto_diag;
            black_box(goto_comb);
        });
    });
}

#[bench]
pub fn bench_bishop_hyperbola2(b: &mut Bencher) {
    use crate::board::Square::*;
    let sq = E5;
    let bb = sq.to_bb();
    let occ = Bitboard::empty();
    let masks = HYPQUINMASKS[sq as usize];
    let diagmask = masks.diagonal;
    let antimask = masks.anti_diagonal;

    b.iter(|| {
        black_box({
            let goto_comb = MoveGen::hyperbola2([occ, occ], [bb, bb], [diagmask, antimask])
                .into_iter()
                .reduce(|a, b| a | b)
                .unwrap();

            black_box(goto_comb);
        });
    });
}

#[bench]
pub fn bench_rook_hyperbola1(b: &mut Bencher) {
    use crate::board::Square::*;
    let sq = E5;
    let bb = sq.to_bb();
    let occ = Bitboard::empty();
    let masks = HYPQUINMASKS[sq as usize];
    let rankmask = masks.rank;
    let filemask = masks.file;

    b.iter(|| {
        black_box({
            let goto_rank = MoveGen::hyperbola_quintessence_rank(occ, bb, rankmask);
            let goto_file = MoveGen::hyperbola_quintessence(occ, bb, filemask);
            let goto_comb = goto_file | goto_rank;
            black_box(goto_comb);
        });
    });
}

#[bench]
pub fn bench_rook_hyperbola2(b: &mut Bencher) {
    use crate::board::Square::*;
    let sq = E5;
    let bb = sq.to_bb();
    let occ = Bitboard::empty();
    let masks = HYPQUINMASKS[sq as usize];
    let rankmask = masks.rank;
    let filemask = masks.file;

    b.iter(|| {
        black_box({
            let (ropm, rs) = MoveGen::pre_hyprank(occ, bb, rankmask);
            let mut goto_comb_rf =
                MoveGen::hyperbola2([occ, ropm.0], [bb, ropm.1], [filemask, ropm.2]);
            goto_comb_rf[1] = MoveGen::post_hyprank(goto_comb_rf[1], rs);
            let goto_comb_rf = goto_comb_rf.into_iter().reduce(|a, b| a | b).unwrap();

            black_box(goto_comb_rf);
        });
    });
}

#[bench]
pub fn bench_queen_hyperbola2_alt(b: &mut Bencher) {
    use crate::board::Square::*;
    let sq = E5;
    let bb = sq.to_bb();
    let occ = Bitboard::empty();
    let masks = HYPQUINMASKS[sq as usize];
    let diagmask = masks.diagonal;
    let antimask = masks.anti_diagonal;
    let rankmask = masks.rank;
    let filemask = masks.file;

    b.iter(|| {
        black_box({
            let (ropm, rs) = MoveGen::pre_hyprank(occ, bb, rankmask);
            let mut goto_comb_rf =
                MoveGen::hyperbola2([occ, ropm.0], [bb, ropm.1], [filemask, ropm.2]);
            goto_comb_rf[1] = MoveGen::post_hyprank(goto_comb_rf[1], rs);
            let goto_comb_rf = goto_comb_rf.into_iter().reduce(|a, b| a | b).unwrap();
            let goto_a = MoveGen::hyperbola_quintessence(occ, bb, antimask);
            let goto_d = MoveGen::hyperbola_quintessence(occ, bb, diagmask);
            let goto_comb = goto_a | goto_d | goto_comb_rf;
            black_box(goto_comb);
        });
    });
}
