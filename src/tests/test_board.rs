use crate::{
    bitboard::Bitboard,
    board::{self, *},
    moves::Move,
};

#[test]
pub fn move_piece() {
    let mut board = Board::default();
    let mov = Move::new(Square::E2, Square::E4);
    let from = Bitboard::from(mov.from_sq());
    let to = Bitboard::from(mov.to_sq());

    println!("{}", board);
    board.make_move(mov);

    let expected = Board::from_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1");
    println!("{}", from);
    println!("{}", to);
    println!("what {} {}", mov.from_sq(), mov.to_sq());

    println!("{}", board);
    println!("{}", expected);
    assert_eq!(board, expected);
}

#[test]
pub fn capture_piece() {
    let mut board = Board::default();
    let mov = Move::new(Square::E2, Square::E7);

    let expected = Board::from_fen("rnbqkbnr/ppppPppp/8/8/8/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1");
    board.make_move(mov);
    assert_eq!(board, expected);
}

#[test]
pub fn en_passant_white() {
    let mut board = Board::default();
    let mov1 = Move::new(Square::E2, Square::E4);
    let mov2 = Move::new(Square::A7, Square::A6);
    let mov3 = Move::new(Square::E4, Square::E5);
    let mov4 = Move::new(Square::D7, Square::D5);
    let mov5 = Move::new(Square::E5, Square::D6);

    let expected = Board::from_fen("rnbqkbnr/1pp1pppp/p2P4/8/8/8/PPPP1PPP/RNBQKBNR b KQkq - 0 3");
    println!("{} \n{} {}", board, board.white_castle, board.black_castle);
    board.make_move(mov1);
    println!("{} \n{} {}", board, board.white_castle, board.black_castle);
    board.make_move(mov2);
    println!("{} \n{} {}", board, board.white_castle, board.black_castle);
    board.make_move(mov3);
    println!("{} \n{} {}", board, board.white_castle, board.black_castle);
    board.make_move(mov4);
    println!("{} \n{} {}", board, board.white_castle, board.black_castle);
    board.make_move(mov5);
    println!("{} \n{} {}", board, board.white_castle, board.black_castle);
    assert_eq!(board, expected);
}

#[test]
pub fn en_passant_black() {
    let mut board = Board::default();
    let mov1 = Move::new(Square::A2, Square::A3);
    let mov2 = Move::new(Square::E7, Square::E5);
    let mov3 = Move::new(Square::A3, Square::A4);
    let mov4 = Move::new(Square::E5, Square::E4);
    let mov5 = Move::new(Square::D2, Square::D4);
    let mov6 = Move::new(Square::E4, Square::D3);

    let expected = Board::from_fen("rnbqkbnr/pppp1ppp/8/8/P7/3p4/1PP1PPPP/RNBQKBNR w KQkq - 0 6");
    println!("{} \n{} {}", board, board.white_castle, board.black_castle);
    board.make_move(mov1);
    println!("{} \n{} {}", board, board.white_castle, board.black_castle);
    board.make_move(mov2);
    println!("{} \n{} {}", board, board.white_castle, board.black_castle);
    board.make_move(mov3);
    println!("{} \n{} {}", board, board.white_castle, board.black_castle);
    board.make_move(mov4);
    println!("{} \n{} {}", board, board.white_castle, board.black_castle);
    board.make_move(mov5);
    println!("{} \n{} {}", board, board.white_castle, board.black_castle);
    board.make_move(mov6);
    println!("{} \n{} {}", board, board.white_castle, board.black_castle);
    assert_eq!(board, expected);
}

#[test]
pub fn promote_pawn() {
    let mut board = Board::from_fen("8/3P4/8/8/8/8/8/8 w - - 0 1");
    let mov = Move::newp(Square::D7, Square::D8, Piece::Knight);

    board.make_move(mov);
    let expected = Board::from_fen("3N4/8/8/8/8/8/8/8 b - - 0 1");
    assert_eq!(expected, board);
}

#[test]
pub fn white_castle_short() {
    let mut board = Board::from_fen("rnbqkbnr/pppppppp/8/8/3B4/5N2/PPPPPPPP/RNBQK2R w KQkq - 0 1");
    let mov = Move::new(Square::E1, Square::G1);
    board.make_move(mov);

    let expected = Board::from_fen("rnbqkbnr/pppppppp/8/8/3B4/5N2/PPPPPPPP/RNBQ1RK1 b kq - 1 1");
    println!("{}", expected);
    println!("{}", board);
    assert_eq!(expected, board);
}

#[test]
pub fn bitboard_iter() {
    {
        let bb = Bitboard(0);
        for pos in bb {
            assert!(false);
        }
    }
    {
        let bb = Bitboard(13);
        let mut counter = 0;
        for pos in bb {
            counter += 1;
            println!("{}", pos.bitscan_lsb());
        }
        assert_eq!(3, counter);
    }
}
