#[cfg(test)]
use crate::{
    bitboard::Bitboard,
    board::{Board, Player::*, Square::*},
    movegen::{DefaultMoveGen, HYPQUINMASKS, MoveGen},
    moves::{DefaultMoveList, Move, MoveList},
};
#[cfg(test)]
const FULL: Bitboard = Bitboard::full();

#[test]
pub fn pawn_push_white() {
    unsafe {
        std::env::set_var("RUST_BACKTRACE", "1");
    }

    let board = Board::from_fen("K6k/8/8/8/8/8/4P3/8 w - - 0 1");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);
    movegen.pawn_moves::<DefaultMoveList, false>(&board, &mut move_list);

    move_list.sort_unstable();

    let mut expected = DefaultMoveList::new();
    expected.push(Move::new(E2, E4));
    expected.push(Move::new(E2, E3));
    expected.sort_unstable();

    assert_eq!(expected, move_list);
}

#[test]
pub fn pawn_push_white_blocked() {
    {
        let board = Board::from_fen("K6k/8/8/8/8/4p3/4P3/8 w - - 0 1");
        let mut move_list = DefaultMoveList::new();
        let movegen = DefaultMoveGen::new(&board);
        movegen.pawn_moves::<DefaultMoveList, false>(&board, &mut move_list);

        move_list.sort_unstable();
        let expected = DefaultMoveList::new();
        assert_eq!(expected, move_list);
    }
}

#[test]
pub fn between_square_file_thing() {
    let rank1 = 1;
    let rank2 = 3;
    let file1 = 4;
    // let file2 = 4;

    let mut bb = 0u64;
    let bot = rank1.min(rank2);
    let top = rank1.max(rank2);

    let mut it = bot;
    // println!("bot {} top {}", bot, top);
    while it <= top {
        let pos = 1u64 << (8 * it + file1);

        bb |= pos;
        // println!("it {}", it);
        it += 1;
    }
    // println!("{}", bb);
    assert_eq!(3, bb.count_ones());
}

#[test]
pub fn rook_attack() {
    let board = Board::from_fen("K3k3/6B1/8/1P2R1q1/8/4p3/4P3/8 w - - 0 1");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);
    movegen.rook_moves::<DefaultMoveList, false>(&board, &mut move_list, FULL);

    assert_eq!(9, move_list.len());
}

#[test]
pub fn rook_pinned() {
    let board = Board::from_fen("4k3/6B1/8/1K2R2q/8/4p3/4P3/8 w - - 0 1");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);
    movegen.rook_moves::<DefaultMoveList, false>(&board, &mut move_list, FULL);

    assert_eq!(5, move_list.len());
}

#[test]
pub fn rook_king_checked() {
    let board = Board::from_fen("4k3/6B1/8/1K2q1R1/8/4p1p1/4P3/8 w - - 0 1");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.rook_moves::<DefaultMoveList, false>(&board, &mut move_list, FULL);
    assert_eq!(1, move_list.len());
    assert_eq!(Move::new(G5, E5), move_list.pop());
}

#[test]
pub fn hypquinmask_diagonal_thing() {
    let diag = &HYPQUINMASKS[24 + 6].diagonal;

    assert_eq!(4, diag.get().count_ones());
}

#[test]
pub fn rook_king_checked_block() {
    let board = Board::from_fen("4k3/6B1/8/1K2q3/8/2R1p1p1/4P3/8 w - - 0 1");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);
    movegen.rook_moves::<DefaultMoveList, false>(&board, &mut move_list, FULL);

    assert_eq!(1, move_list.len());
    assert_eq!(Move::new(C3, C5), move_list.pop());
}

#[test]
pub fn black_pawn_double_push() {
    let board = Board::from_fen("7k/3p4/8/8/8/8/8/7K b - - 0 1");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.pawn_moves::<DefaultMoveList, false>(&board, &mut move_list);
    assert_eq!(2, move_list.len());
    // assert_eq!(Move::new(Square::C3, Square::C5), move_list.pop());
}

#[test]
pub fn bishop_move_diag() {
    let board = Board::from_fen("rnbqkbnr/ppppp1pp/8/5p2/4P3/8/PPPP1PPP/RN1QKBNR w KQkq f6 0 2");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.bishop_moves::<DefaultMoveList, false>(&board, &mut move_list, FULL);
    assert_eq!(5, move_list.len());
}

#[test]
pub fn black_pinned_pawn_case() {
    let board = Board::from_fen("rnbqkbnr/1ppppppp/8/pB6/4P3/8/PPPP1PPP/RNBQK1NR b KQkq - 1 2");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.pawn_moves::<DefaultMoveList, false>(&board, &mut move_list);
    assert_eq!(12, move_list.len());
}

#[test]
pub fn king_miss_legal_case() {
    let board = Board::from_fen("rnbqkb1r/1ppppppp/7n/p7/4P3/8/PPPPKPPP/RNBQ1BNR w kq - 2 3");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.king_moves::<DefaultMoveList, false>(&board, &mut move_list, FULL);
    assert_eq!(4, move_list.len());
}

#[test]
pub fn some_kind_of_en_passant_miss() {
    let board = Board::from_fen("rnbqkbnr/2pppppp/p7/Pp6/8/8/1PPPPPPP/RNBQKBNR w KQkq b6 0 3");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.pawn_moves::<DefaultMoveList, false>(&board, &mut move_list);
    assert_eq!(15, move_list.len());
}

#[test]
pub fn king_xray_check_avoid() {
    let board = Board::from_fen("rnb1kbnr/pppp1ppp/8/4p3/5P1q/8/PPPPPKPP/RNBQ1BNR w kq - 2 3");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.generate_moves(&board, &mut move_list);
    assert_eq!(3, move_list.len());
}

#[test]
pub fn illegal_castle_case() {
    let board =
        Board::from_fen("r3k2r/p1ppqNb1/bn2pnp1/3P4/1p2P3/2N2Q1p/PPPBBPPP/R3K2R b KQkq - 0 1");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.generate_moves(&board, &mut move_list);
    assert_eq!(44, move_list.len());
}

#[test]
pub fn missing_castle_case() {
    let board =
        Board::from_fen("1r2k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/P1N2Q1p/1PPBBPPP/R3K2R w KQk - 1 2");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.generate_moves(&board, &mut move_list);
    assert_eq!(50, move_list.len());
}

#[test]
pub fn illegal_fakepin_en_passant_case() {
    let board = Board::from_fen("8/2p5/3p4/KP5r/1R2Pp1k/8/6P1/8 b - e3 0 1");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.generate_moves(&board, &mut move_list);
    assert_eq!(16, move_list.len());
}

#[test]
pub fn illegal_fakepin_en_passant_case2() {
    let board = Board::from_fen("8/8/3p4/KPp4r/1R2Pp1k/8/6P1/8 w - c6 0 2");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.generate_moves(&board, &mut move_list);
    assert_eq!(13, move_list.len());
}

#[test]
pub fn missing_en_passant_case() {
    let board = Board::from_fen("8/8/3p4/1Pp4r/1K5k/5p2/4P1P1/1R6 w - c6 0 3");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.generate_moves(&board, &mut move_list);
    assert_eq!(7, move_list.len());
}

#[test]
pub fn missing_en_passant_case2() {
    let board = Board::from_fen("rnbqkb1r/ppppp1pp/7n/4Pp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.generate_moves(&board, &mut move_list);
    assert_eq!(31, move_list.len());
}

#[test]
pub fn white_in_check() {
    let board = Board::from_fen("7k/8/8/3K4/8/3r4/8/8 w - - 0 1");
    let checked = DefaultMoveGen::in_check(&board);

    assert!(checked);
}

#[test]
pub fn black_in_check() {
    let board = Board::from_fen("7k/8/4K3/8/7R/8/8/8 b - - 0 1");
    let checked = DefaultMoveGen::in_check(&board);

    assert!(checked);
}

#[test]
pub fn badness_en_passant_check() {
    let board = Board::from_fen("1nb3B1/1rp5/p3p2r/k1b1NpNp/Pp5P/5KPR/1P1BB3/4R3 b - a3 0 46");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    eprintln!("pinned\n{}", movegen.pinned);

    movegen.generate_moves(&board, &mut move_list);
    assert_eq!(23, move_list.len());
}

#[test]
pub fn badness_en_passant_check2() {
    let board = Board::from_fen("7K/8/8/1k6/2Pp4/8/4B3/8 b - c3 0 1");

    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.generate_moves(&board, &mut move_list);
    assert_eq!(7, move_list.len());
}

/*
 * 8/1k1nR2p/pp1P4/2pn2NP/2p5/P7/1PbP4/R1B1KQ2 w - - 18 41
 * d2d3 a6a5 f1h1 a5a4 b2b4
 * Missing move a4b3
 * Missing move c4b3
 *
 * 8/1k1nR2p/1p1P4/2pn2NP/pPp5/P2P4/2b5/R1B1K2Q b - b3 0 43
 */
#[test]
pub fn badness_en_passant_check3() {
    let mut board = Board::from_fen("8/1k1nR2p/pp1P4/2pn2NP/2p5/P7/1PbP4/R1B1KQ2 w - - 18 41");
    board
        .make_move(Move::from("d2d3"))
        .make_move(Move::from("a6a5"))
        .make_move(Move::from("f1h1"))
        .make_move(Move::from("a5a4"))
        .make_move(Move::from("b2b4"));

    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    eprintln!("{}", board.enp_square);
    eprintln!("{}", board);

    movegen.generate_moves(&board, &mut move_list);
    eprintln!("{}", move_list);
    assert_eq!(17, move_list.len());

    // let mut engine: Engine<DefaultMoveGen> = Engine::new();
    // engine.set_board(board);
    // // let res = engine.perft::<true, true>(4);
    // let res = engine.perft::<true, true>(5);
    //
    // // assert_eq!(1119557, res.0);
    // assert_eq!(34978063, res.0);
}

#[test]
pub fn badness_en_passant_check3_2() {
    let mut board = Board::from_fen("8/1k1nR2p/1p1P4/p1pn2NP/2p5/P2P4/1Pb5/R1B1KQ2 w - - 0 42");
    let mov = Move::from("d3d4");
    board.make_move(mov);

    let movegen1 = DefaultMoveGen::new(&board);
    let res = Board::from_fen("8/1k1nR2p/1p1P4/p1pn2NP/2pP4/P7/1Pb5/R1B1KQ2 b - - 0 42");
    let movegen2 = DefaultMoveGen::new(&res);
    eprintln!("{}", board);
    eprintln!("{}", res);
    assert_eq!(board, res);
    assert_eq!(movegen1, movegen2);
}

// missing move c4d3
#[test]
pub fn badness_en_passant_check4() {
    let mut board = Board::from_fen("8/1k1nR2p/pp1P4/2pn2NP/2p5/P7/1PbP4/R1B1KQ2 w - - 18 41");
    board
        .make_move(Move::from("b2b3"))
        .make_move(Move::from("a6a5"))
        .make_move(Move::from("a3a4"))
        .make_move(Move::from("b7a6"))
        .make_move(Move::from("d2d4"));

    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);
    movegen.generate_moves(&board, &mut move_list);
    assert_eq!(24, move_list.len());
}

#[test]
pub fn test_pin_idea() {
    let board = Board::from_fen("7k/3r4/3N4/3K3r/2R5/1q1B1P2/q7/3r3b w - - 0 1");

    let pinned = DefaultMoveGen::pin_idea(&board, D5, White);
    assert_eq!(Bitboard(8796162752512), pinned)

    // 8796162752512
    // 8796160131072
}
