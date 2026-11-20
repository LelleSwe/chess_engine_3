#[cfg(test)]
use crate::{board::Board, engine::Engine, movegen::DefaultMoveGen, moves::Move};

#[test]
pub fn finds_best() {
    let mut engine: Engine<DefaultMoveGen> = Engine::new();
    engine.set_board(Board::from_fen(
        "1k6/1pp2Q2/p7/4q3/5R2/7P/P5PK/1r6 b - - 0 1",
    ));

    // let _ = engine.add_btime("9999");
    let mov = engine.search();
    let exp = Move::from("b1f1");

    assert_eq!(exp, mov)
}
