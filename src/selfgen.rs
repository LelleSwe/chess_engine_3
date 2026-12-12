use core::clone::Clone;
use core::iter::{self};
use core::time::Duration;
use core::{error::Error, iter::Iterator};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::panic::AssertUnwindSafe;
use std::panic::catch_unwind;
use std::random::random;
use std::sync::{Arc, Mutex};
use std::thread::{self, sleep};
use std::time::Instant;

use crate::eval::eval;
use crate::movegen::is_legal;
use crate::moves::{DefaultMoveList, MoveList};
use crate::viriformat::*;
use crate::zobrist::next;
use crate::{board::Board, engine::Engine, moves::Move};

pub struct SelfGen {
    pub open_seeds: Vec<u64>,
    pub threads: usize,
    pub shared: Arc<Mutex<Shared>>,
    pub adj_draw: Option<(i32, i32, i32)>,
    pub adj_win: Option<(i32, i32, i32)>,
}

pub struct Shared {
    pub open_list: Vec<String>,
    pub seen_positions: usize,
    pub seen_games: usize,
    pub target_poss: usize,
    pub out_writer: BufWriter<File>,
}

// eh probably good enough. No reuse at least
fn next_seed(seed: &mut u64, abn: (u128, u128, u128)) -> u64 {
    *seed = ((abn.0 * *seed as u128 + abn.1) % abn.2) as u64;
    *seed
}
const ABN: (u128, u128, u128) = (
    8255976203155957667,
    8801002080178268113,
    5545926495828813551,
);

impl SelfGen {
    pub fn new(
        out: &str,
        opening: &str,
        threads: usize,
        seed: Option<u64>,
        seed_store: Option<&str>,
        adj_draw: Option<(i32, i32, i32)>,
        adj_win: Option<(i32, i32, i32)>,
    ) -> Result<Self, Box<dyn Error>> {
        let out_file = OpenOptions::new()
            .append(false)
            .write(true)
            .create(true)
            .open(out)?;
        let in_file = OpenOptions::new().read(true).open(opening)?;
        let mut seed = seed.unwrap_or(random(..));
        let seeds = iter::repeat_with(|| next_seed(&mut seed, ABN))
            .take(threads)
            .collect::<Vec<_>>();
        let open_list = BufReader::new(in_file)
            .lines()
            // bruh why ? not work here
            .map(|e| e.unwrap())
            .collect::<Vec<_>>();
        let out_writer = BufWriter::new(out_file);

        let shared = Shared {
            open_list: open_list,
            seen_positions: 0,
            seen_games: 0,
            target_poss: 0,
            out_writer,
        };

        Ok(Self {
            open_seeds: seeds,
            threads,
            shared: Arc::new(Mutex::new(shared)),
            adj_draw,
            adj_win,
        })
    }

    pub fn get_opening(open_list: &Vec<String>, idx: usize) -> Board {
        Board::from_fen(open_list[idx].trim())
    }

    pub fn run(&mut self, target: usize, softnodes: &str, hardnodes: &str) {
        {
            let mut shar = self.shared.lock().unwrap();
            shar.target_poss = target;
        }

        let mut workers = Vec::new();
        for &seed in &self.open_seeds {
            let shared = Arc::clone(&self.shared);
            let soft = softnodes.to_owned();
            let hard = hardnodes.to_owned();
            let adjd = self.adj_draw.clone();
            let adjw = self.adj_win.clone();

            let builder = thread::Builder::new().stack_size(32 * 1024 * 1024); // 32 MiB
            let knegare = builder.spawn(move || {
                let mut engine1 = Box::new(Engine::new());
                engine1.set_tt_size(16);
                let mut engine2 = Box::new(Engine::new());
                engine2.set_tt_size(16);
                Self::worker_run(shared, engine1, engine2, seed, soft, hard, adjd, adjw);
            });
            workers.push(knegare);
        }

        let start = Instant::now();
        loop {
            sleep(Duration::from_secs(1));
            let time = Instant::now();
            let mut shar = self.shared.lock().unwrap();
            shar.out_writer.flush().unwrap();
            const W: usize = 40;
            let mut chars = ['.'; W];
            let sect = (W * shar.seen_positions) / shar.target_poss;
            for i in 0..sect.min(W) {
                chars[i] = '#';
            }
            let nps = (shar.seen_positions as f64 / (time - start).as_secs() as f64) as usize;
            let remain = (shar.target_poss - shar.seen_positions) / nps;
            let time_rem = format!(
                "{:02}h { :02}m {:02}s",
                remain / 3600,
                (remain % 3600) / 60,
                remain % 60
            );

            eprint!(
                "\r[{}] seen {} / {} positions, {} games, {} pos/s, {} left",
                chars.iter().collect::<String>(),
                shar.seen_positions,
                shar.target_poss,
                shar.seen_games,
                nps,
                time_rem
            );
            if shar.seen_positions >= shar.target_poss {
                break;
            }
        }
    }

    pub fn worker_run(
        shared: Arc<Mutex<Shared>>,
        mut engine1: Box<Engine>,
        mut engine2: Box<Engine>,
        seed: u64,
        softnodes: String,
        hardnodes: String,
        adj_draw: Option<(i32, i32, i32)>,
        adj_win: Option<(i32, i32, i32)>,
    ) {
        let mut seed = [seed, 321];
        // let mut remain_plies = 1;
        engine1.suppress_print = true;
        // engine2.suppress_print = true;

        'aaaaa: loop {
            let mut seen_games = 0;
            let mut seen_positions = 0;
            let uho_idx;
            let board;
            {
                let shar = shared.lock().unwrap();
                if shar.seen_positions >= shar.target_poss {
                    return;
                }

                uho_idx = next(&mut seed) as usize % shar.open_list.len();
                board = Self::get_opening(&shar.open_list, uho_idx);
            }
            // eprintln!("{}", board);
            engine1.new_game();
            // engine2.new_game();
            let mut game = Game::new(board.clone(), uho_idx);

            engine1.set_board(board.clone());
            // engine2.set_board(board);
            // init random
            for _ in 0..6 + next(&mut seed) % 2 {
                let mut move_list = DefaultMoveList::new();
                engine1.ensure_movegen();
                // engine2.ensure_movegen();
                engine1
                    .get_movegen()
                    .unwrap()
                    .generate_moves(engine1.get_board(), &mut move_list);
                // in case of accidental mate
                if engine1.game_outcome() != -1 {
                    continue 'aaaaa;
                }

                let idx = next(&mut seed) as usize % move_list.len();
                let mov = move_list[idx];

                match catch_unwind(AssertUnwindSafe(|| engine1.make_move(mov))) {
                    Err(_) => continue 'aaaaa,
                    Ok(_) => (),
                };
                game.add_ms(mov, 0);
                // engine2.make_move(mov);
            }
            engine1.add_softnodes(&softnodes).unwrap();
            engine1.add_hardnodes(&hardnodes).unwrap();
            let _ = engine1.search();
            let probcut = engine1.statis.best_score();
            if probcut.abs() > 2500 {
                continue 'aaaaa;
            }

            let mut best_score = 0;
            let mut best_move = Move::null();
            // let mut max_loop = 5;
            let outcome = loop {
                engine1.ensure_movegen();
                let outcome = engine1.game_outcome();
                if outcome != -1 {
                    break outcome;
                }
                let outcome = game.should_draw_win(&adj_draw, &adj_win);
                if outcome != -1 {
                    break outcome;
                }

                engine1.add_softnodes(&softnodes).unwrap();
                engine1.add_hardnodes(&hardnodes).unwrap();
                let _ = engine1.search();

                // not clear why this happens
                // just gonna try and do a re-search, see what happens
                if engine1.movescores.size() == 0 {
                    engine1.add_softnodes(&softnodes).unwrap();
                    engine1.add_hardnodes(&hardnodes).unwrap();
                    let mov = engine1.search();
                    eprintln!(
                        "found move {} at score {}",
                        mov,
                        engine1.statis.best_score()
                    );
                    eprintln!("{}", engine1.get_board());
                    eprintln!("Player: {:?}", engine1.get_board().player);
                    eprintln!("White castle: {}", engine1.get_board().white_castle);
                    eprintln!("Black castle: {}", engine1.get_board().black_castle);
                    eprintln!("En passant square: \n{}", engine1.get_board().enp_square);

                    if engine1.movescores.size() == 0 {
                        eprintln!("triggered size fail");
                        let mut move_list = DefaultMoveList::new();
                        engine1.ensure_movegen();
                        // engine2.ensure_movegen();
                        engine1
                            .get_movegen()
                            .unwrap()
                            .generate_moves(engine1.get_board(), &mut move_list);
                        eprintln!("{}", &move_list);
                        continue 'aaaaa;
                    }
                }
                // remain_plies -= 1;
                // so I read on stockfish discord that a few random moves every now and then is good
                // for training. However, I suspect that this fails horribly for me because it's
                // possible that like the top 1 move is +5, and then everything else is -5 and so
                // accidentally picking badly causes it to fail horribly and pollute the training
                // data with occasional flips where the score falls off hard. Also I still had like
                // 2% duplicates which isn't that bad so probably doesn't matter?
                // Actually it could matter. Now it's fully deterministic, so not getting any
                // randomness. Try a small aspiration-like diff that makes acceptable range and pick
                // from that? Although score could be fucked from alpha-beta? Or is fine? Well, the
                // normal alpha-beta won't be accurate anyway since that's also alpha-beta, so
                // probably fine I think. I'm probably gonna try putting a 15-cp acceptable interval
                // at some point and seeing how it goes
                //
                // did some more pondering and research, and 1. I need to sort movescores using a stable sort instead
                // of unstable since alpha-beta will converge every move into the same score as
                // depth increaeses, so everyone but the first may be inaccurate, which leads to 2.
                // to actually do this random deviation I need to search with multipv, but that shreds
                // per-move efficiency so I'm a bit worried that the results for my moves will be bad

                // engine1.movescores.sort_by_key(|e| -e.1);
                // let base = engine1.movescores[0].1;
                // let (mov, score) = if remain_plies == 0 {
                //     let last = engine1
                //         .movescores
                //         .partition_point(|e| e.1 + 15 > base)
                //         .max(1)
                //         .min(5);
                //     let idx = (next(&mut seed) as usize % last).min(engine1.movescores.size() - 1);
                //     remain_plies = 2 + next(&mut seed) % 3;
                //     engine1.movescores[idx]
                // } else {
                //     engine1.movescores[0]
                // };
                let &(mov, score) = engine1
                    .movescores
                    .iter()
                    .reduce(|acc, ms| if ms.1 > acc.1 { ms } else { acc })
                    .unwrap();

                // maybe tt move illegal or smth? Try a re-search?
                engine1.ensure_movegen();
                if !is_legal(engine1.get_movegen().unwrap(), engine1.get_board(), mov) {
                    // max_loop -= 1;
                    // just in case it's something truly strange so we don't permastall thread
                    // eprintln!("triggered illegal fail");
                    // eprintln!(
                    //     "tt? {}",
                    //     engine1
                    //         .tt
                    //         .get(engine1.get_board().hash)
                    //         .is_some_and(|e| e.best_move == mov)
                    // );
                    // if max_loop == 0 {
                    continue 'aaaaa;
                    // }
                    // continue;
                }
                best_move = mov;
                best_score = score;
                {
                    let mut move_list = DefaultMoveList::new();
                    engine1.ensure_movegen();
                    // engine2.ensure_movegen();
                    engine1
                        .get_movegen()
                        .unwrap()
                        .generate_moves(engine1.get_board(), &mut move_list);
                    if !move_list.contains(mov) {
                        eprintln!("triggered containment fail");
                        continue 'aaaaa;
                    }
                }
                match catch_unwind(AssertUnwindSafe(|| engine1.make_move(mov))) {
                    Err(_) => {
                        eprintln!("{}:{}, yeah.", file!(), line!());
                        continue 'aaaaa;
                    }
                    Ok(_) => (),
                };
                game.add_ms(best_move, best_score);
            };

            game.set_winner(outcome as u8);

            seen_games += 1;
            seen_positions += game.movescores.len();
            {
                let mut shar = shared.lock().unwrap();
                shar.write_game(game).unwrap();
                shar.seen_positions += seen_positions;
                shar.seen_games += seen_games;
            }
        }
    }
}

impl Shared {
    pub fn write_game(&mut self, game: Game) -> Result<(), Box<dyn Error>> {
        let mut v = Vec::with_capacity(1024);
        if game.format(&mut v).is_err() {
            eprintln!("\nformatting game failed... for some reason");
            return Ok(());
        }

        self.out_writer.write_all(v.as_ref())?;
        Ok(())
    }
}
