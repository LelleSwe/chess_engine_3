#[cfg(test)]
mod __ {
    use core::iter::{IntoIterator, Iterator, from_fn};

    use crate::{
        board::{Board, Player},
        engine::Engine,
        movegen::MoveGen,
        moves::{DefaultMoveList, Move},
    };

    #[test]
    pub fn finds_best() {
        let mut engine: Engine = Engine::new();
        engine.set_board(Board::from_fen(
            "1k6/1pp2Q2/p7/4q3/5R2/7P/P5PK/1r6 b - - 0 1",
        ));

        let _ = engine.add_btime("0999");
        let mov = engine.search();
        let exp = Move::from("b1f1");

        assert_eq!(exp, mov)
    }

    fn open_puzzles() -> impl Iterator<Item = (&'static str, usize, Vec<Move>)> {
        let base = include_str!("./lichess_puzzles.txt");
        let mut iter = base.split('\n').skip(1);
        // for i in iter.clone().take(10) {
        //     eprintln!("{}", i);
        // }

        from_fn(move || {
            // if iter.size_hint().0 > 0 {
            if let Some(fen) = iter.next() {
                // let fen = iter.next().unwrap();
                let move_count = usize::from_str_radix(iter.next().unwrap(), 10).unwrap();
                let moves = iter
                    .next()
                    .unwrap()
                    .split_whitespace()
                    .map(|e| Move::from(e))
                    .collect();

                Some((fen, move_count, moves))
            } else {
                None
            }
        })
    }

    #[test]
    pub fn solve_puzzles() {
        let puzzles = open_puzzles();
        let mut count = 0;

        // panic!("{}", puzzles.size_hint().0);

        let mut engine = Engine::new();
        let _ = engine.add_wtime("9000");
        let _ = engine.add_btime("9000");
        engine.suppress_print = true;
        for (fen, _, moves) in puzzles {
            let board = Board::from_fen(fen);
            engine.set_board(board);
            engine.make_move(moves[0]);
            engine.search();

            let pvs = engine.pv_table.moves();
            for (expected, actual) in moves.into_iter().skip(1).zip(pvs) {
                // let actual = pvs.next().unwrap();
                assert_eq!(expected, actual, "at {} got through {} puzzles", fen, count);
            }
            count += 1;
        }

        assert_eq!(2201, count)
    }

    // position fen rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1 moves b1c3 b8c6 c3b1 c6b8 b1c3 b8c6 c3b1 c6b8
    #[test]
    pub fn is_3rep() {
        let mut engine = Engine::new();
        let board = Board::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
        engine.set_board(board);

        let moves = ["b1c3", "b8c6", "c3b1", "c6b8"].map(|e| Move::from(e));

        for &mov in moves.iter().cycle().take(8) {
            engine.make_move(mov);
        }
        assert!(engine.is_3rep());
        engine.undo_move();
        assert!(!engine.is_3rep());
        engine.make_move(moves[3]);
        assert!(engine.is_3rep());
    }

    // this test is kind of weird
    // seems very dependent on depth and shit
    // should I just set fixed like 12 depth?
    #[test]
    pub fn perpetual_check() {
        let mut engine = Engine::new();
        let board = Board::from_fen("8/pp6/3k3p/1Q6/3P4/P6q/1PP5/5R1K w - - 0 1");
        engine.set_board(board);
        let _ = engine.add_wtime("3000");
        let _ = engine.add_btime("3000");

        engine.search();
        assert_eq!(0, engine.statis.best_score());
        let line = format!("{}", engine.pv_table);
        println!("{}", engine.pv_table);
        let poss = [
            "pv h1g1 h3g3 g1h1 g3h3 h1g1 h3g3 g1h1 g3h3",
            "pv h1g1 h3g3 g1h1 g3h3",
        ];
        assert!(poss.contains(&line.as_str()));
        // assert_eq!("123", )
        // panic!();
    }

    #[test]
    // #[ignore = "reason"]
    pub fn test_see() {
        use crate::board::Square::*;
        let board = Board::from_fen("7b/8/1QQQ1P2/7n/7k/5r2/5r2/K7 b - - 0 1");
        let mov = Move::new(H5, F6);
        let white_pin = MoveGen::pin_idea(&board, board.white_king.into(), Player::White);
        let black_pin = MoveGen::pin_idea(&board, board.black_king.into(), Player::Black);
        let wb_pin = (white_pin, black_pin);

        let eval = MoveGen::see(&board, wb_pin, mov);
        assert_eq!(100, eval);
        let eval_thres = MoveGen::see_threshold(&board, wb_pin, mov, 100);
        assert!(eval_thres);
        let eval_thres = MoveGen::see_threshold(&board, wb_pin, mov, 101);
        assert!(!eval_thres);
        // panic!("{}", eval)
    }

    #[test]
    pub fn test_see_no_recap() {
        use crate::board::Square::*;
        let board = Board::from_fen("8/8/5P2/7n/7k/8/8/K7 b - - 0 1");
        let mov = Move::new(H5, F6);
        let white_pin = MoveGen::pin_idea(&board, board.white_king.into(), Player::White);
        let black_pin = MoveGen::pin_idea(&board, board.black_king.into(), Player::Black);
        let wb_pin = (white_pin, black_pin);

        let eval = MoveGen::see(&board, wb_pin, mov);
        assert_eq!(100, eval);
        let eval_thres = MoveGen::see_threshold(&board, wb_pin, mov, 100);
        assert!(eval_thres);
        let eval_thres = MoveGen::see_threshold(&board, wb_pin, mov, 101);
        assert!(!eval_thres);
        // panic!("{}", eval)
    }

    #[test]
    pub fn test_see_1_recap() {
        use crate::board::Square::*;
        let board = Board::from_fen("8/8/1Q3P2/7n/7k/8/8/K7 b - - 0 1");
        let mov = Move::new(H5, F6);
        let white_pin = MoveGen::pin_idea(&board, board.white_king.into(), Player::White);
        let black_pin = MoveGen::pin_idea(&board, board.black_king.into(), Player::Black);
        let wb_pin = (white_pin, black_pin);

        let eval = MoveGen::see(&board, wb_pin, mov);
        assert_eq!(-200, eval);
        let eval_thres = MoveGen::see_threshold(&board, wb_pin, mov, -200);
        assert!(eval_thres);
        let eval_thres = MoveGen::see_threshold(&board, wb_pin, mov, -199);
        assert!(!eval_thres);
        // panic!("{}", eval)
    }

    #[test]
    pub fn test_see_dont_recap() {
        use crate::board::Square::*;
        let board = Board::from_fen("7b/8/1Q3P2/7n/7k/8/8/K7 b - - 0 1");
        let mov = Move::new(H5, F6);
        let white_pin = MoveGen::pin_idea(&board, board.white_king.into(), Player::White);
        let black_pin = MoveGen::pin_idea(&board, board.black_king.into(), Player::Black);
        let wb_pin = (white_pin, black_pin);

        let eval = MoveGen::see(&board, wb_pin, mov);
        assert_eq!(100, eval);
        let eval_thres = MoveGen::see_threshold(&board, wb_pin, mov, 100);
        assert!(eval_thres);
        let eval_thres = MoveGen::see_threshold(&board, wb_pin, mov, 101);
        assert!(!eval_thres);
        // panic!("{}", eval)
    }
    #[test]
    pub fn test_see_2_recap() {
        use crate::board::Square::*;
        let board = Board::from_fen("7b/8/1Q3P2/7n/7k/5R2/8/K7 b - - 0 1");
        let mov = Move::new(H5, F6);
        let white_pin = MoveGen::pin_idea(&board, board.white_king.into(), Player::White);
        let black_pin = MoveGen::pin_idea(&board, board.black_king.into(), Player::Black);
        let wb_pin = (white_pin, black_pin);

        let eval = MoveGen::see(&board, wb_pin, mov);
        assert_eq!(0, eval);
        let eval_thres = MoveGen::see_threshold(&board, wb_pin, mov, 0);
        assert!(eval_thres);
        let eval_thres = MoveGen::see_threshold(&board, wb_pin, mov, 1);
        assert!(!eval_thres);
        // panic!("{}", eval)
    }

    #[test]
    pub fn test_see_undefended() {
        use crate::board::Square::*;
        let board = Board::from_fen("8/8/5P2/7n/7k/8/8/K7 b - - 0 1");
        let mov = Move::new(H5, F6);
        let white_pin = MoveGen::pin_idea(&board, board.white_king.into(), Player::White);
        let black_pin = MoveGen::pin_idea(&board, board.black_king.into(), Player::Black);
        let wb_pin = (white_pin, black_pin);

        let eval = MoveGen::see(&board, wb_pin, mov);
        assert_eq!(100, eval);
        let eval_thres = MoveGen::see_threshold(&board, wb_pin, mov, 100);
        assert!(eval_thres);
        let eval_thres = MoveGen::see_threshold(&board, wb_pin, mov, 101);
        assert!(!eval_thres);
        // panic!("{}", eval)
    }

    #[test]
    pub fn test_see_0() {
        use crate::board::Square::*;
        let board = Board::from_fen("4N3/8/5N2/7n/7k/8/8/K7 b - - 0 1");
        let mov = Move::new(H5, F6);
        let white_pin = MoveGen::pin_idea(&board, board.white_king.into(), Player::White);
        let black_pin = MoveGen::pin_idea(&board, board.black_king.into(), Player::Black);
        let wb_pin = (white_pin, black_pin);

        let eval = MoveGen::see(&board, wb_pin, mov);
        assert_eq!(0, eval);
        let eval_thres = MoveGen::see_threshold(&board, wb_pin, mov, 0);
        assert!(eval_thres);
        let eval_thres = MoveGen::see_threshold(&board, wb_pin, mov, 1);
        assert!(!eval_thres);
        // panic!("{}", eval)
    }

    #[test]
    pub fn test_see_king_recap_0() {
        use crate::board::Square::*;
        let board = Board::from_fen("3BN3/8/5N2/4k2n/8/8/8/K7 b - - 0 1");
        let mov = Move::new(H5, F6);
        let white_pin = MoveGen::pin_idea(&board, board.white_king.into(), Player::White);
        let black_pin = MoveGen::pin_idea(&board, board.black_king.into(), Player::Black);
        let wb_pin = (white_pin, black_pin);

        let eval = MoveGen::see(&board, wb_pin, mov);
        assert_eq!(0, eval);
        let eval_thres = MoveGen::see_threshold(&board, wb_pin, mov, 0);
        assert!(eval_thres);
        let eval_thres = MoveGen::see_threshold(&board, wb_pin, mov, 1);
        assert!(!eval_thres);
        // panic!("{}", eval)
    }

    #[test]
    pub fn test_see_king_recap_1() {
        use crate::board::Square::*;
        let board = Board::from_fen("4N3/8/5N2/4k2n/8/8/8/K7 b - - 0 1");
        let mov = Move::new(H5, F6);
        let white_pin = MoveGen::pin_idea(&board, board.white_king.into(), Player::White);
        let black_pin = MoveGen::pin_idea(&board, board.black_king.into(), Player::Black);
        let wb_pin = (white_pin, black_pin);

        let eval = MoveGen::see(&board, wb_pin, mov);
        assert_eq!(300, eval);
        let eval_thres = MoveGen::see_threshold(&board, wb_pin, mov, 300);
        assert!(eval_thres);
        let eval_thres = MoveGen::see_threshold(&board, wb_pin, mov, 301);
        assert!(!eval_thres);
        // panic!("{}", eval)
    }

    #[test]
    pub fn test_incremental_nnue() {
        let mut engine = Engine::new();
        engine.set_tt_size(16);

        let mut move_list = DefaultMoveList::new();
        engine.ensure_movegen();
        engine
            .get_movegen()
            .unwrap()
            .generate_moves(engine.get_board(), &mut move_list);

        for &mov in move_list.iter() {
            engine.make_move(mov);
            eprintln!("outer loop, mov {}", mov);

            let static_score = engine.nnue.eval(engine.get_board());
            let increm_score = engine.neval();
            assert_eq!(static_score, increm_score);

            let mut move_list2 = DefaultMoveList::new();
            engine.ensure_movegen();
            engine
                .get_movegen()
                .unwrap()
                .generate_moves(engine.get_board(), &mut move_list2);
            for &mov2 in move_list2.iter() {
                engine.make_move(mov2);
                eprintln!("inner loop, mov {}", mov2);

                let static_score = engine.nnue.eval(engine.get_board());
                let increm_score = engine.neval();
                assert_eq!(static_score, increm_score);

                engine.undo_move();
            }

            engine.undo_move();
        }
    }
}
