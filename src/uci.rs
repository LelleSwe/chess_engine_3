use std::{
    io::{Write, stdin, stdout},
    time::Instant,
};

use crate::{
    bitboard::Bitboard,
    board::*,
    engine::Engine,
    movegen::DefaultMoveGen,
    moves::{DefaultMoveList, Move},
};

pub fn uci() {
    let mut engine: Engine<DefaultMoveGen, DefaultMoveList> = Engine::new();

    let inp = stdin();
    loop {
        let mut buf = String::new();
        buf.clear();
        let _ = inp.read_line(&mut buf);
        let mut parts = buf.split_ascii_whitespace();
        let arg1 = match parts.next() {
            None => "",
            Some(s) => s,
        };

        match arg1 {
            "uci" => {
                println!("id name bengan bot 3\nid author Leonard Jarlskog\nuciok");
            }
            "print" => {
                let arg = match parts.next() {
                    None => "",
                    Some(s) => s,
                };

                let _ = match arg {
                    "board" => {
                        println!("{}", engine.get_board());
                        println!("White castle: {}", engine.get_board().white_castle);
                        println!("Black castle: {}", engine.get_board().black_castle);
                        println!("En passant square: \n{}", engine.get_board().enp_square);
                    }
                    "bitboard" => {
                        let bb = u64::from_str_radix(parts.next().unwrap(), 16).unwrap();
                        println!("{}", Bitboard::from(bb));
                    }
                    _ => (),
                };
            }

            "moves" => {
                while let Some(arg) = parts.next() {
                    let mov: Move = arg.into();
                    println!("making move: {}", mov);
                    engine.make_move(mov);
                }
            }

            "position" => {
                while let Some(arg) = parts.next() {
                    let _ = match arg {
                        "fen" => {
                            let board = Board::from_fen_parts(
                                parts.next().unwrap(),
                                parts.next().unwrap(),
                                parts.next().unwrap(),
                                parts.next().unwrap(),
                                parts.next().unwrap(),
                                parts.next().unwrap(),
                            );
                            engine.set_board(board);
                        }
                        "startpos" => {
                            let board = Board::default();
                            engine.set_board(board);
                        }
                        _ => (),
                    };
                }
            }

            "perft" => {
                let mut depth = 1;
                let mut debug = false;
                let mut time = false;
                while let Some(arg) = parts.next() {
                    let _ = match u32::from_str_radix(arg, 10) {
                        Ok(s) => depth = s,
                        Err(_) => (),
                    };
                    let _ = match arg {
                        "debug" => debug = true,
                        "time" => time = true,
                        _ => (),
                    };
                }
                let (start, end);
                start = Instant::now();
                // println!("perfting with debug enabled: {} on depth {}", debug, depth);
                let tot = if debug {
                    engine.perft::<true>(depth)
                } else {
                    engine.perft::<false>(depth)
                };
                println!("{}", tot);
                if time {
                    end = Instant::now();
                    println!(
                        "time taken: {} seconds\nnps: {}",
                        (end - start).as_secs_f64(),
                        tot as f64 / (end - start).as_secs_f64()
                    );
                }
            }

            "isready" => {
                println!("readyok");
            }

            "quit" => {
                break;
            }

            _ => (),
        }

        let _ = stdout().flush();
    }
}
