use std::{
    fs::OpenOptions,
    io::{Write, stdin, stdout},
    sync::Arc,
    time::Instant,
};

use crate::{
    bench::bench,
    bitboard::Bitboard,
    board::*,
    engine::Engine,
    eval::eval,
    moves::Move,
    search::{MAX_PVS, USE_NNUE},
    selfgen::SelfGen,
    transtable::perfttt::PerftTT,
    viriformat::{Game, VFMode, VFStat, pretty_print_list},
};

pub fn uci() {
    let mut tt_size = 16;
    let mut engine: Box<Engine> = Box::new(Engine::new());
    engine.set_tt_size(tt_size);
    let mut best_move = Move::null();
    let mut perft_tt = None;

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
                println!("id name bengan bot 3\nid author Leonard Jarlskog");
                println!(
                    "option name Hash type spin default {} min 1 max 512",
                    tt_size
                );
                println!(
                    "option name MultiPV type spin default 1 min 1 max {}",
                    MAX_PVS
                );
                println!("uciok");
            }
            "ucinewgame" => {
                engine.new_game();
                println!("isready")
            }
            "print" => {
                let arg = match parts.next() {
                    None => "",
                    Some(s) => s,
                };

                let _ = match arg {
                    "board" => {
                        println!("{}", engine.get_board());
                        println!("Player: {:?}", engine.get_board().player);
                        println!("White castle: {}", engine.get_board().white_castle);
                        println!("Black castle: {}", engine.get_board().black_castle);
                        println!("En passant square: \n{}", engine.get_board().enp_square);
                    }
                    "check" => {
                        engine.ensure_movegen();
                        let mg = engine.get_movegen().unwrap();
                        println!("{}", mg.checkers);
                        println!("{}", mg.threatened);
                    }
                    "bitboard" => {
                        let bb = u64::from_str_radix(parts.next().unwrap(), 16).unwrap();
                        println!("{}", Bitboard::from(bb));
                    }
                    "weights" => {
                        println!("{}", engine.nnue);
                    }
                    "movescores" => {
                        engine.movescores.sort_by_key(|e| -e.1);
                        engine
                            .movescores
                            .iter()
                            .for_each(|e| print!("({}, {}) ", e.0, e.1));
                        println!()
                    }
                    "multiscore" => {
                        let mut ms = engine.pv_table().get_multi_lines();
                        ms.sort_by_key(|e| -e.1);
                        ms.iter().for_each(|(mov, score)| {
                            print!("{} ", score);
                            for (i, c) in mov.iter().enumerate() {
                                print!("{}", c);
                                if i + 1 != mov.len() {
                                    print!(" ");
                                }
                            }
                            println!();
                        });
                    }
                    _ => (),
                };
            }
            "setoption" => {
                while let Some(arg) = parts.next() {
                    match arg {
                        "Hash" => {
                            if let Some("value") = parts.next() {
                                let value = parts
                                    .next()
                                    .map(|e| usize::from_str_radix(e, 10).ok())
                                    .flatten()
                                    .unwrap_or(0);
                                tt_size = value;
                                engine.set_tt_size(tt_size);
                            }
                        }
                        "MultiPV" => {
                            if let Some("value") = parts.next() {
                                let value = parts
                                    .next()
                                    .map(|e| usize::from_str_radix(e, 10).ok())
                                    .flatten()
                                    .unwrap_or(0);
                                engine.set_multipv(value);
                            }
                        }

                        _ => (),
                    }
                }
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
                        "moves" => {
                            while let Some(movestr) = parts.next() {
                                let mov = Move::from(movestr);
                                // eprintln!("{}", mov);
                                engine.make_move(mov);
                            }
                        }
                        _ => (),
                    };
                }
            }

            "go" => {
                while let Some(arg) = parts.next() {
                    let _ = match arg {
                        "btime" => engine.add_btime(parts.next().unwrap()),
                        "wtime" => engine.add_wtime(parts.next().unwrap()),
                        "binc" => engine.add_binc(parts.next().unwrap()),
                        "winc" => engine.add_winc(parts.next().unwrap()),
                        "movestogo" => engine.add_movestogo(parts.next().unwrap()),
                        "depth" => engine.add_depth(parts.next().unwrap()),
                        "movetime" => engine.add_movetime(parts.next().unwrap()),
                        "softnodes" => engine.add_softnodes(parts.next().unwrap()),
                        "hardnodes" => engine.add_hardnodes(parts.next().unwrap()),
                        _ => Ok(()),
                    };
                }
                let best = engine.search();
                println!("bestmove {}", best);
                best_move = best;
            }

            "perft" => {
                let mut depth = 1;
                let mut debug = false;
                let mut time = false;
                let mut bulk = false;

                if perft_tt.is_none() {
                    perft_tt = Some(Arc::new(PerftTT::new(1 << 20)));
                }

                while let Some(arg) = parts.next() {
                    let _ = match u32::from_str_radix(arg, 10) {
                        Ok(s) => depth = s,
                        Err(_) => (),
                    };
                    let _ = match arg {
                        "debug" => debug = true,
                        "bulk" => bulk = true,
                        "time" => time = true,
                        _ => (),
                    };
                }
                let (start, end);
                start = Instant::now();
                let board = engine.get_board().clone();
                // println!("perfting with debug enabled: {} on depth {}", debug, depth);
                let tot = match (debug, bulk) {
                    (true, true) => {
                        Engine::init_perft::<true, true>(perft_tt.as_ref().unwrap(), board, depth)
                    }
                    (true, false) => {
                        Engine::init_perft::<true, false>(perft_tt.as_ref().unwrap(), board, depth)
                    }
                    (false, true) => {
                        Engine::init_perft::<false, true>(perft_tt.as_ref().unwrap(), board, depth)
                    }
                    (false, false) => {
                        Engine::init_perft::<false, false>(perft_tt.as_ref().unwrap(), board, depth)
                    }
                };
                println!("{}", tot.0);
                if time {
                    end = Instant::now();
                    println!(
                        "time taken: {} seconds\n total nodes: {}\nnps: {:.0}",
                        (end - start).as_secs_f64(),
                        tot.1,
                        tot.1 as f64 / (end - start).as_secs_f64()
                    );
                }
            }

            "isready" => {
                println!("readyok");
            }

            "quit" => {
                break;
            }

            "eval" => {
                engine.ensure_movegen();
                println!(
                    "hce  {}",
                    eval(engine.get_movegen().unwrap(), engine.get_board())
                );
                if USE_NNUE {
                    println!("incremental nnue {}", engine.neval());
                } else {
                    println!("static nnue {}", engine.nnue.eval(engine.get_board()));
                }
                // let (stm, nstm) = engine.get_accums();
                // let mut white = Vec::new();
                // let mut black = Vec::new();
                // for (&a, &b) in stm.inner.iter().zip(nstm.inner.iter()).take(16) {
                //     white.push(a);
                //     black.push(b);
                // }
                // pretty_print_list(&white);
                // pretty_print_list(&black);
            }

            "makebest" => {
                engine.make_move(best_move);
            }

            "playrandom" => {
                engine.make_random();
            }

            "datagen" => {
                let mut softnodes = "";
                let mut hardnodes = "";
                let mut _games = 0;
                let mut out = "";
                let mut book = "";
                let mut seed = None;
                let mut seed_store = None;
                let mut threads = 1;
                let mut positions = 0;
                let mut adj_draw = None;
                let mut adj_win = None;
                while let Some(arg) = parts.next() {
                    let _ = match arg {
                        "games" => _games = parts.next().unwrap().trim().parse().unwrap(),
                        "softnodes" => softnodes = parts.next().unwrap(),
                        "hardnodes" => hardnodes = parts.next().unwrap(),
                        "out" => out = parts.next().unwrap(),
                        "book" => book = parts.next().unwrap(),
                        "seed" => seed = Some(parts.next().unwrap().trim().parse().unwrap()),
                        "seed_store" => seed_store = Some(parts.next().unwrap()),
                        "threads" => threads = parts.next().unwrap().trim().parse().unwrap(),
                        "positions" => positions = parts.next().unwrap().trim().parse().unwrap(),
                        "adj_draw" => {
                            let adj_draw_moves_min = parts.next().unwrap().trim().parse().unwrap();
                            let adj_draw_moves = parts.next().unwrap().trim().parse().unwrap();
                            let adj_draw_scores = parts.next().unwrap().trim().parse().unwrap();
                            adj_draw = Some((adj_draw_moves_min, adj_draw_moves, adj_draw_scores));
                        }
                        "adj_win" => {
                            let adj_win_moves_min = parts.next().unwrap().trim().parse().unwrap();
                            let adj_win_moves = parts.next().unwrap().trim().parse().unwrap();
                            let adj_win_scores = parts.next().unwrap().trim().parse().unwrap();
                            adj_win = Some((adj_win_moves_min, adj_win_moves, adj_win_scores));
                        }

                        _ => (),
                    };
                }

                let mut datagen =
                    match SelfGen::new(out, book, threads, seed, seed_store, adj_draw, adj_win) {
                        Ok(s) => s,
                        Err(s) => panic!("{:?}", s),
                    };
                datagen.run(positions, softnodes, hardnodes);
                break;
            }

            "viriformat" => {
                let mut out = "";
                while let Some(arg) = parts.next() {
                    let _ = match arg {
                        "out" => out = parts.next().unwrap(),
                        _ => (),
                    };
                }

                let mut game = Game::new(engine.init_board.clone(), 0);
                game.set_score(engine.nnue.eval(&engine.init_board) as i16);
                let mut board = engine.init_board.clone();
                for &mov in &engine.moves {
                    game.add_ms(mov, 132);
                    board.make_move(mov);
                }
                let mut v = Vec::new();
                game.format(&mut v).unwrap();
                let mut writer = OpenOptions::new()
                    .append(false)
                    .write(true)
                    .create(true)
                    .open(out)
                    .unwrap();
                dbg!(&v);
                writer.write_all(v.as_ref()).unwrap();
            }
            "viristat" => {
                let mut mode = VFMode::Analyze;
                let mut in_file = None;
                let mut out_file = None;
                let mut forbid_multi = false;
                while let Some(s) = parts.next() {
                    match s {
                        "in" => in_file = Some(parts.next().unwrap()),
                        "out" => out_file = Some(parts.next().unwrap()),
                        "mode" => {
                            mode = match parts.next().unwrap().to_lowercase().as_str() {
                                "analyze" => VFMode::Analyze,
                                "validate" => VFMode::Validate,
                                "fixwdl" => VFMode::FixWdl,
                                "sanitize" => VFMode::Sanitize,
                                _ => panic!("input valid"),
                            }
                        }
                        "forbid_multi" => forbid_multi = true,
                        _ => (),
                    }
                }
                assert!(if in_file.is_some() && out_file.is_some() {
                    in_file.unwrap() != out_file.unwrap()
                } else {
                    true
                });
                // let file = parts.next().unwrap();
                let mut stats = VFStat::new(in_file.unwrap(), mode, out_file, forbid_multi);
                stats.run();
            }
            "bench" => bench(&mut engine),

            _ => (),
        }

        let _ = stdout().flush();
    }
}
