use crate::{board::Board, moves::Move};

#[test]
fn move_piece() {
    let mut start = Board::from_fen("rnbqkb1r/pppppppp/7B/8/8/3P4/PPP1PPPP/RN1QKBNR b KQkq - 0 1");
    let mov1 = Move::from("a7a6");
    let mov2 = Move::from("a7a5");
    let mut res1 = start.clone();
    res1.make_move(mov1);
    let mut res2 = start.clone();
    res2.make_move(mov2);

    assert_ne!(res1.hash, res2.hash);
}
