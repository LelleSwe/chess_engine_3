use crate::{
    bitboard::Bitboard,
    board::{self, Board, Square},
    movegen::{self, BETWEEN_SQUARES, DefaultMoveGen, HYPQUINMASKS, MoveGen},
    moves::{DefaultMoveList, Move, MoveList},
};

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
    expected.push(Move::new(Square::E2, Square::E4));
    expected.push(Move::new(Square::E2, Square::E3));
    expected.sort_unstable();

    for mov in move_list.iter() {
        println!(
            "from {} to {} promotion {}",
            mov.from_sq(),
            mov.to_sq(),
            mov.promotion()
        );
    }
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
        for mov in move_list.iter() {
            println!(
                "from {} to {} promotion {}",
                mov.from_sq(),
                mov.to_sq(),
                mov.promotion()
            );
        }
        println!(
            "{}",
            BETWEEN_SQUARES[Square::E2 as usize][Square::E4 as usize]
        );
        println!(
            "{}",
            BETWEEN_SQUARES[Square::E4 as usize][Square::E2 as usize]
        );
        assert_eq!(expected, move_list);
    }
}

#[test]
pub fn between_square_file_thing() {
    let rank1 = 1;
    let rank2 = 3;
    let file1 = 4;
    let file2 = 4;

    let mut bb = 0u64;
    let bot = rank1.min(rank2);
    let top = rank1.max(rank2);

    let mut it = bot;
    println!("bot {} top {}", bot, top);
    while it <= top {
        let pos = 1u64 << (8 * it + file1);

        bb |= pos;
        println!("it {}", it);
        it += 1;
    }
    println!("{}", bb);
    assert_eq!(3, bb.count_ones());
}

#[test]
pub fn rook_attack() {
    let board = Board::from_fen("K3k3/6B1/8/1P2R1q1/8/4p3/4P3/8 w - - 0 1");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);
    movegen.rook_moves::<DefaultMoveList, false>(&board, &mut move_list);

    for mov in move_list.iter() {
        println!(
            "from {} to {} promotion {}",
            mov.from_sq(),
            mov.to_sq(),
            mov.promotion()
        );
    }
    println!("{} \n{}", movegen.checkcnt, movegen.checkers);
    println!("{}", movegen.rook_attacks::<false>(&board));
    assert_eq!(9, move_list.len());
}

#[test]
pub fn rook_pinned() {
    let board = Board::from_fen("4k3/6B1/8/1K2R2q/8/4p3/4P3/8 w - - 0 1");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);
    movegen.rook_moves::<DefaultMoveList, false>(&board, &mut move_list);

    for mov in move_list.iter() {
        println!(
            "from {} to {} promotion {}",
            mov.from_sq(),
            mov.to_sq(),
            mov.promotion()
        );
    }
    println!("{}", move_list.to_targets());
    println!("{} \n{}", movegen.checkcnt, movegen.checkers);
    println!("{}", movegen.rook_attacks::<false>(&board));
    assert_eq!(5, move_list.len());
}

#[test]
pub fn rook_king_checked() {
    let board = Board::from_fen("4k3/6B1/8/1K2q1R1/8/4p1p1/4P3/8 w - - 0 1");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    println!("Generating moves");
    movegen.rook_moves::<DefaultMoveList, false>(&board, &mut move_list);

    println!("{}", board);
    println!("{}", HYPQUINMASKS[u8::from(Square::G5) as usize].rank);
    for mov in move_list.iter() {
        println!(
            "from {} to {} promotion {}",
            mov.from_sq(),
            mov.to_sq(),
            mov.promotion()
        );
    }
    println!("{}", move_list.to_targets());
    println!(
        "{} \n{} \n{}",
        movegen.checkcnt, movegen.checkers, movegen.checkslide
    );
    println!("{}", movegen.rook_attacks::<false>(&board));
    assert_eq!(1, move_list.len());
    assert_eq!(Move::new(Square::G5, Square::E5), move_list.pop());
}

#[test]
pub fn hypquinmask_diagonal_thing() {
    let diag = &HYPQUINMASKS[24 + 6].diagonal;
    println!("{}", diag);

    assert_eq!(4, diag.get().count_ones());
}

#[test]
pub fn rook_king_checked_block() {
    let board = Board::from_fen("4k3/6B1/8/1K2q3/8/2R1p1p1/4P3/8 w - - 0 1");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);
    movegen.rook_moves::<DefaultMoveList, false>(&board, &mut move_list);

    for mov in move_list.iter() {
        println!(
            "from {} to {} promotion {}",
            mov.from_sq(),
            mov.to_sq(),
            mov.promotion()
        );
    }
    println!("{}", move_list.to_targets());
    println!(
        "{} \n{} \n{}",
        movegen.checkcnt, movegen.checkers, movegen.checkslide
    );
    println!("{}", movegen.rook_attacks::<false>(&board));
    assert_eq!(1, move_list.len());
    assert_eq!(Move::new(Square::C3, Square::C5), move_list.pop());
}

#[test]
pub fn black_pawn_double_push() {
    let board = Board::from_fen("7k/3p4/8/8/8/8/8/7K b - - 0 1");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.pawn_moves::<DefaultMoveList, false>(&board, &mut move_list);
    for mov in move_list.iter() {
        println!(
            "from {} to {} promotion {}",
            mov.from_sq(),
            mov.to_sq(),
            mov.promotion()
        );
    }
    println!("{}", move_list.to_targets());
    assert_eq!(2, move_list.len());
    // assert_eq!(Move::new(Square::C3, Square::C5), move_list.pop());
}

#[test]
pub fn bishop_move_diag() {
    let board = Board::from_fen("rnbqkbnr/ppppp1pp/8/5p2/4P3/8/PPPP1PPP/RN1QKBNR w KQkq f6 0 2");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.bishop_moves::<DefaultMoveList, false>(&board, &mut move_list);
    for mov in move_list.iter() {
        println!(
            "from {} to {} promotion {}",
            mov.from_sq(),
            mov.to_sq(),
            mov.promotion()
        );
    }
    println!("{}", move_list.to_targets());
    println!("{}", movegen.bishop_attacks::<false>(&board));
    assert_eq!(5, move_list.len());
}

#[test]
pub fn black_pinned_pawn_case() {
    let board = Board::from_fen("rnbqkbnr/1ppppppp/8/pB6/4P3/8/PPPP1PPP/RNBQK1NR b KQkq - 1 2");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.pawn_moves::<DefaultMoveList, false>(&board, &mut move_list);
    for mov in move_list.iter() {
        println!(
            "from {} to {} promotion {}",
            mov.from_sq(),
            mov.to_sq(),
            mov.promotion()
        );
    }
    let pawn = Bitboard::from(Square::D7);
    println!("{}", move_list.to_targets());
    // println!("{}", movegen.pawn_attacks::<false>(&board));
    println!("{}", movegen.diag_pin);
    println!("{}", movegen.pin_mask(pawn, Bitboard::full()));
    println!(
        "{}",
        BETWEEN_SQUARES[Square::E8 as usize][Square::B5 as usize]
    );
    println!(
        "{}",
        BETWEEN_SQUARES[Square::B5 as usize][Square::E8 as usize]
    );
    assert_eq!(12, move_list.len());
}

#[test]
pub fn king_miss_legal_case() {
    let board = Board::from_fen("rnbqkb1r/1ppppppp/7n/p7/4P3/8/PPPPKPPP/RNBQ1BNR w kq - 2 3");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.king_moves::<DefaultMoveList, false>(&board, &mut move_list);
    for mov in move_list.iter() {
        println!(
            "from {} to {} promotion {}",
            mov.from_sq(),
            mov.to_sq(),
            mov.promotion()
        );
    }

    println!("pinned? \n{}", movegen.pinned);
    println!("{}", move_list.to_targets());
    println!("can attack it? \n{}", movegen.king_attacks::<false>(&board));
    println!("threatened? \n{}", movegen.threatened);
    println!("{}", movegen.diag_pin);
    // println!("{}", movegen.pin_mask(pawn, Bitboard::full()));
    assert_eq!(4, move_list.len());
}

#[test]
pub fn some_kind_of_en_passant_miss() {
    let board = Board::from_fen("rnbqkbnr/2pppppp/p7/Pp6/8/8/1PPPPPPP/RNBQKBNR w KQkq b6 0 3");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.pawn_moves::<DefaultMoveList, false>(&board, &mut move_list);
    for mov in move_list.iter() {
        println!(
            "from {} to {} promotion {}",
            mov.from_sq(),
            mov.to_sq(),
            mov.promotion()
        );
    }

    println!("en passant square? \n{}", board.enp_square);
    println!("pinned? \n{}", movegen.pinned);
    println!("{}", move_list.to_targets());
    println!("can attack it? \n{}", movegen.pawn_attacks::<false>(&board));
    println!("threatened? \n{}", movegen.threatened);
    println!("{}", movegen.diag_pin);
    // println!("{}", movegen.pin_mask(pawn, Bitboard::full()));
    assert_eq!(15, move_list.len());
}

#[test]
pub fn king_xray_check_avoid() {
    let board = Board::from_fen("rnb1kbnr/pppp1ppp/8/4p3/5P1q/8/PPPPPKPP/RNBQ1BNR w kq - 2 3");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.generate_moves(&board, &mut move_list);
    for mov in move_list.iter() {
        println!(
            "from {} to {} promotion {}",
            mov.from_sq(),
            mov.to_sq(),
            mov.promotion()
        );
    }

    println!("en passant square? \n{}", board.enp_square);
    println!("pinned? \n{}", movegen.pinned);
    println!("{}", move_list.to_targets());
    println!("threatened? \n{}", movegen.threatened);
    println!("{}", movegen.diag_pin);
    // println!("{}", movegen.pin_mask(pawn, Bitboard::full()));
    assert_eq!(3, move_list.len());
}

#[test]
pub fn illegal_castle_case() {
    let board =
        Board::from_fen("r3k2r/p1ppqNb1/bn2pnp1/3P4/1p2P3/2N2Q1p/PPPBBPPP/R3K2R b KQkq - 0 1");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.generate_moves(&board, &mut move_list);
    for mov in move_list.iter() {
        println!(
            "from {} to {} promotion {}",
            mov.from_sq(),
            mov.to_sq(),
            mov.promotion()
        );
    }

    println!("en passant square? \n{}", board.enp_square);
    println!("pinned? \n{}", movegen.pinned);
    println!("{}", move_list.to_targets());
    println!("threatened? \n{}", movegen.threatened);
    println!("{}", movegen.diag_pin);
    // println!("{}", movegen.pin_mask(pawn, Bitboard::full()));
    assert_eq!(44, move_list.len());
}

#[test]
pub fn missing_castle_case() {
    let board =
        Board::from_fen("1r2k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/P1N2Q1p/1PPBBPPP/R3K2R w KQk - 1 2");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.generate_moves(&board, &mut move_list);
    for mov in move_list.iter() {
        println!(
            "from {} to {} promotion {}",
            mov.from_sq(),
            mov.to_sq(),
            mov.promotion()
        );
    }

    println!("en passant square? \n{}", board.enp_square);
    println!("pinned? \n{}", movegen.pinned);
    println!("{}", move_list.to_targets());
    println!("threatened? \n{}", movegen.threatened);
    println!("{}", movegen.diag_pin);
    // println!("{}", movegen.pin_mask(pawn, Bitboard::full()));
    assert_eq!(50, move_list.len());
}

#[test]
pub fn illegal_fakepin_en_passant_case() {
    let board = Board::from_fen("8/2p5/3p4/KP5r/1R2Pp1k/8/6P1/8 b - e3 0 1");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.generate_moves(&board, &mut move_list);
    for mov in move_list.iter() {
        println!(
            "from {} to {} promotion {}",
            mov.from_sq(),
            mov.to_sq(),
            mov.promotion()
        );
    }

    println!("en passant square? \n{}", board.enp_square);
    println!("pinned? \n{}", movegen.pinned);
    println!("{}", move_list.to_targets());
    println!("threatened? \n{}", movegen.threatened);
    println!("{}", movegen.diag_pin);
    // println!("{}", movegen.pin_mask(pawn, Bitboard::full()));
    assert_eq!(16, move_list.len());
}

#[test]
pub fn illegal_fakepin_en_passant_case2() {
    let board = Board::from_fen("8/8/3p4/KPp4r/1R2Pp1k/8/6P1/8 w - c6 0 2");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.generate_moves(&board, &mut move_list);
    for mov in move_list.iter() {
        println!(
            "from {} to {} promotion {}",
            mov.from_sq(),
            mov.to_sq(),
            mov.promotion()
        );
    }

    println!("en passant square? \n{}", board.enp_square);
    println!("pinned? \n{}", movegen.pinned);
    println!("{}", move_list.to_targets());
    println!("threatened? \n{}", movegen.threatened);
    println!("{}", movegen.diag_pin);
    // println!("{}", movegen.pin_mask(pawn, Bitboard::full()));
    assert_eq!(13, move_list.len());
}

#[test]
pub fn missing_en_passant_case() {
    let board = Board::from_fen("8/8/3p4/1Pp4r/1K5k/5p2/4P1P1/1R6 w - c6 0 3");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.generate_moves(&board, &mut move_list);
    for mov in move_list.iter() {
        println!(
            "from {} to {} promotion {}",
            mov.from_sq(),
            mov.to_sq(),
            mov.promotion()
        );
    }

    println!("en passant square? \n{}", board.enp_square);
    println!("pinned? \n{}", movegen.pinned);
    println!("{}", move_list.to_targets());
    println!("threatened? \n{}", movegen.threatened);
    println!("{}", movegen.diag_pin);
    // println!("{}", movegen.pin_mask(pawn, Bitboard::full()));
    assert_eq!(7, move_list.len());
}

#[test]
pub fn missing_en_passant_case2() {
    let board = Board::from_fen("rnbqkb1r/ppppp1pp/7n/4Pp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3");
    let mut move_list = DefaultMoveList::new();
    let movegen = DefaultMoveGen::new(&board);

    movegen.generate_moves(&board, &mut move_list);
    for mov in move_list.iter() {
        println!(
            "from {} to {} promotion {}",
            mov.from_sq(),
            mov.to_sq(),
            mov.promotion()
        );
    }

    println!("en passant square? \n{}", board.enp_square);
    println!("pinned? \n{}", movegen.pinned);
    println!("{}", move_list.to_targets());
    println!("threatened? \n{}", movegen.threatened);
    println!("{}", movegen.diag_pin);
    // println!("{}", movegen.pin_mask(pawn, Bitboard::full()));
    assert_eq!(31, move_list.len());
}
