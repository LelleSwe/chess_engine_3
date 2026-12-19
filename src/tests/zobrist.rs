#[cfg(test)]
mod __ {
    use core::{clone::Clone, convert::From};
    use std::{collections::HashMap, time::Instant};

    use crate::{
        board::Board,
        engine::Engine,
        moves::{DefaultMoveList, Move},
        zobrist::Zobrist,
    };

    #[test]
    fn move_piece() {
        let start = Board::from_fen("rnbqkb1r/pppppppp/7B/8/8/3P4/PPP1PPPP/RN1QKBNR b KQkq - 0 1");
        let mov1 = Move::from("a7a6");
        let mov2 = Move::from("a7a5");
        let mut res1 = start.clone();
        res1.make_move(mov1);
        let mut res2 = start.clone();
        res2.make_move(mov2);

        assert_ne!(res1.hash, res2.hash);
    }

    fn recurse(
        engine: &mut Engine,
        hash_map: &mut HashMap<Zobrist, Board>,
        board_map: &mut HashMap<Board, Zobrist>,
        depth: usize,
        start: Instant,
    ) {
        // if start.elapsed().as_millis() > 1000 {
        //     return;
        // }
        if depth == 0 {
            let board = engine.get_board().clone();
            let hash = board.hash;
            assert_eq!(Zobrist::derive(&board), hash);

            // if let Some(other) = board_map.get(&board) {
            //     assert_eq!(&hash, other);
            // } else {
            //     board_map.insert(board.clone(), hash);
            // }
            if let Some(other) = hash_map.get(&hash) {
                assert_eq!(&board, other);
            } else {
                hash_map.insert(hash, board);
            }

            return;
        }
        let mut list = DefaultMoveList::new();
        engine.ensure_movegen();
        engine
            .get_movegen()
            .unwrap()
            .generate_moves(engine.get_board(), &mut list);

        for &mov in list.iter() {
            engine.make_move(mov);
            recurse(engine, hash_map, board_map, depth - 1, start);
            engine.undo_move();
        }
    }

    fn brute_existence(fen: &str) {
        let mut engine = Engine::new();
        let board = Board::from_fen(fen);
        engine.set_board(board);
        let mut hash_map = HashMap::new();
        let mut board_map = HashMap::new();
        let start = Instant::now();
        let mut depth = 1;
        // while start.elapsed().as_millis() < 1000 {
        while depth <= 4 {
            recurse(&mut engine, &mut hash_map, &mut board_map, depth, start);
            depth += 1;
        }
        // panic!("{}", map.len());
    }

    #[test]
    pub fn start_pos_brute() {
        brute_existence("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
    }

    #[test]
    #[ignore = "quite slow"]
    pub fn brute_datagen_poses() {
        let positions = [
            "1r6/Rp6/4k3/4N3/p2B4/2P3P1/P4K2/1r1b4 w - - 14 1",
            "r4rk1/ppp2pp1/5q1p/n1bppb2/2B1P3/3P1NP1/PPPN1P1P/R1Q2RK1 w - - 2 1",
            "3k3r/p3p1b1/6p1/7P/1p2N3/8/1PP1N2P/R1B1K3 b - - 0 1",
            "q6r/Q1p1k2p/np2pbp1/8/8/P7/1PP2PPP/RN3RK1 w - - 1 1",
            "3rr1k1/Pp3ppp/1Qb1p3/4R3/3p3P/6P1/3K1P2/3R3q b - - 7 1",
            "1r2r3/1p1Q1bkp/6p1/4P3/7R/2P5/1P4PP/6K1 w - - 7 1",
            "8/1R4pp/5n2/3k1N2/1P6/6P1/5P1P/6K1 w - - 1 1",
            "rn2k3/ppp2pp1/8/3P2P1/2p2PK1/1Pb5/q7/6R1 w q - 0 1",
            "r1q1kb1r/1b2npp1/p2ppn1p/1pp4P/4P3/P1PP4/BP1KQPP1/RNB3NR b kq - 0 1",
            "1r2k2r/pp3p2/2pb1n2/3b1Qp1/3Pn3/3RP2P/1Pq1KP1B/5B1R w - - 4 1",
            "r4b1r/1pqbkppp/3p1n2/2p3N1/2P1P3/2Q5/P1K1BPPP/RN5R w - - 4 1",
            "r1bq1bnr/pp1k1ppp/3pn3/1PpPp3/2PBP2N/8/P4PPP/RN1QKB1R b KQ - 6 1",
            "2b5/p4pk1/1p6/7n/P1P1p2P/1P1nP1r1/2K5/Q7 b - - 1 1",
            "1k6/6p1/1P6/P1K3RP/1PN5/8/5r2/8 b - - 0 1",
            "rn3rk1/pp2ppbp/Bq2bn2/2pp2p1/3P4/1PP1P1P1/P2BNP1P/RN1QK2R w KQ - 3 1",
            "r2qk3/5r2/2p1b2p/2Bn1p2/p3pP2/P1p3P1/2P1N2P/1R1RQ1K1 w q - 2 1",
            "rnbqk2r/pp1p1p2/3b1n2/2p1p2p/4P2P/2NPBPpR/PPP1N1P1/R2QKB2 b kq - 1 1",
            "8/2k4p/3p2p1/3P4/8/2n5/r3p3/4K3 b - - 3 1",
            "2kr3r/pp3p1p/n1p5/8/N1P1pN2/5pP1/PP3P1P/R3K2R b KQ - 0 1",
            "8/1R2p3/3b4/k1pPr3/2P2p1p/3K1P1P/6P1/8 b - - 4 1",
            "r1bk1b1r/1p3pp1/6n1/p1p1npNp/8/1PP5/P5PP/RNK2BBR b - - 3 1",
            "rn1qk1nr/pppb4/3p1ppp/b3p1N1/2B1P3/P4PP1/1BPP3P/RN1QK2R w KQkq - 1 1",
            "1rq3k1/5pp1/2p5/1pPp4/1P1Pb3/R3Pp2/5PpK/Q7 b - - 7 1",
            "rnbqk2r/p4pbp/1ppp1np1/4p3/4P1P1/1PN2Q1P/PBPP1P2/R3KBNR w KQkq - 0 1",
            "r4r2/pp4pp/2ppk3/P6P/1P4R1/5n2/2P3K1/8 b - - 1 1",
            "3r1k2/5Pp1/1p2Bn2/p2Pq2p/7P/Q5P1/5P2/3R2K1 b - - 1 1",
            "4kr2/3b3p/2npn3/3pPp1P/8/1Qp1P1q1/P1P3P1/2KRR3 w - - 0 1",
            "8/1p3pkp/rBn4r/2P5/3pB3/1P3P2/PK4PP/R6R w - - 3 1",
            "r3kb1r/pp2ppp1/4q2p/2p1Qn2/5Pn1/2NP1B2/PPP2P1P/R1B2RK1 w kq - 2 1",
            "8/8/1p2k3/2p3P1/PpP2B2/1P3K1p/2b5/8 w - - 4 1",
            "r1bqkb1r/p2n1pp1/1p2p2p/2p4n/2PP4/P1NB1N2/1P3PPP/1RBQK2R w Kkq - 2 1",
            "2nr2k1/5r2/1p2p1pp/4Pp1n/2PP1P1P/4R1P1/1B3RB1/6K1 w - - 0 1",
            "r1bqk1r1/1pp1bpp1/p2p1n2/n6p/2P1P2P/2NP4/PP1BB1P1/2RQK1NR w Kq - 0 1",
            "r1b3kr/pp1ppp1p/1q4p1/8/2PP4/4B2P/PP2NPP1/2R1K1R1 w - - 1 1",
            "8/2RR4/8/6K1/8/8/1r4k1/8 w - - 13 1",
            "8/8/8/Q4P2/3kn2P/6q1/8/1K6 w - - 4 1",
            "rk3r2/1b3q1p/4p1n1/ppPpPpPQ/R2P4/N7/3B1PP1/5RK1 w - - 0 1",
            "8/1R6/7K/4R3/8/4k3/8/8 b - - 6 1",
            "2kr2r1/pppq2pp/3p1n2/2b2bN1/4N3/1P4PP/P1nPQPBK/R1B2R2 w - - 0 1",
            "8/2p1k1p1/8/p1pB4/P1P5/4q3/PKQ1b3/8 w - - 2 1",
            "1R6/3k1pp1/b3p3/r2p1n1p/8/8/P5PP/2B1R1K1 w - - 1 1",
            "2rr2k1/p6p/8/1p3p1n/3pQ1b1/1P1Pp1Pq/PK2N3/3RR3 w - - 0 1",
            "r1n2rk1/1ppb1ppp/p2p1n2/3P4/2P2Q2/1P5P/P1N2PB1/4RRK1 w - - 3 1",
            "3r1rk1/1p2bpp1/3p4/1p2p1Pp/2p2q1P/P1PbRNR1/BP3P2/6K1 w - - 6 1",
            "2r5/4kp1p/6p1/1p2p3/pP1p1bPP/P1rR4/R1P5/1K6 b - - 2 1",
            "8/3k4/8/5N2/4K3/4P3/5P2/8 w - - 6 1",
            "8/2k5/5P2/4Q3/7K/7P/8/r7 b - - 6 1",
            "4rr1k/ppq4p/2nb1pp1/4p3/8/P1P1BNP1/1P3PKP/R2Q3R w - - 0 1",
            "3R4/8/8/6K1/8/2k5/8/8 w - - 4 1",
            "r2k4/pp1n4/2p2r1b/2nP1N2/6B1/2N5/PP3P2/3RR1K1 b - - 2 1",
        ];

        for fen in positions {
            brute_existence(fen);
        }
    }
}
