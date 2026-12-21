use core::ops::Drop;
use std::fmt::Write as FmtWrite;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, BufWriter, Write as IOWrite};
use std::iter;
use std::mem;
use std::random::random;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use std::thread::{self, sleep};
use std::time::Duration;
use std::time::Instant;
use std::{error::Error, iter::Iterator};

use crate::movegen::{MoveGen, is_legal};
use crate::moves::{DefaultMoveList, MoveList};
use crate::viriformat::*;
use crate::zobrist::next;
use crate::{board::Board, engine::Engine};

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

impl Drop for Shared {
    fn drop(&mut self) {
        self.out_writer.flush().unwrap();
        eprintln!("flushed out");
    }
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
static BLUNDER_SUCC: AtomicU64 = AtomicU64::new(0);
static BLUNDER_FAIL: AtomicU64 = AtomicU64::new(0);
static WIN_ADJS: AtomicU64 = AtomicU64::new(0);
static DRAW_ADJS: AtomicU64 = AtomicU64::new(0);

impl SelfGen {
    pub fn new(
        out: &str,
        opening: &str,
        threads: usize,
        seed: Option<u64>,
        _seed_store: Option<&str>,
        adj_draw: Option<(i32, i32, i32)>,
        adj_win: Option<(i32, i32, i32)>,
    ) -> Result<Self, Box<dyn Error>> {
        let out_file = OpenOptions::new()
            .append(false)
            .write(true)
            .create(true)
            .truncate(true)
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

        eprintln!();
        eprintln!(
            "blunder successes {}, fails {}",
            BLUNDER_SUCC.load(Relaxed),
            BLUNDER_FAIL.load(Relaxed)
        );
        eprintln!(
            "draw adjs {}, win adjs {}",
            DRAW_ADJS.load(Relaxed),
            WIN_ADJS.load(Relaxed)
        );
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
        let mut remain_plies = 1;
        engine1.add_softnodes(&softnodes).unwrap();
        engine1.add_hardnodes(&hardnodes).unwrap();
        engine1.suppress_print = true;
        engine2.add_softnodes(&softnodes).unwrap();
        engine2.add_hardnodes(&hardnodes).unwrap();
        engine2.suppress_print = true;
        // let (mut stm, mut nstm) = (&mut engine1, &mut engine2);
        // stm.use_nnue = false;
        // nstm.use_nnue = false;

        let mut stm = engine1;
        stm.use_nnue = true;
        // nstm.use_nnue = true;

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
            stm.new_game();
            // nstm.new_game();
            let mut game = Game::new(board.clone(), uho_idx);

            stm.set_board(board.clone());
            // nstm.set_board(board.clone());
            // init random
            for _ in 0..8 + next(&mut seed) % 2 {
                let mut move_list = DefaultMoveList::new();
                stm.ensure_movegen();
                // nstm.ensure_movegen();
                stm.get_movegen()
                    .unwrap()
                    .generate_moves(stm.get_board(), &mut move_list);
                // in case of accidental mate
                if stm.game_outcome() != -1 {
                    continue 'aaaaa;
                }

                let idx = next(&mut seed) as usize % move_list.len();
                let mov = move_list[idx];

                // maybe tt move illegal or smth? Try a re-search?
                stm.ensure_movegen();
                if !is_legal(stm.get_movegen().unwrap(), stm.get_board(), mov) {
                    // just in case it's something truly strange so we don't permastall thread
                    // eprintln!("triggered illegal fail");
                    continue 'aaaaa;
                }
                stm.make_move(mov);
                // nstm.make_move(mov);
                game.add_ms(mov, 0);
                // mem::swap(&mut stm, &mut nstm);
                // engine2.make_move(mov);
            }
            let _ = stm.search();
            let probcut = stm.statis.best_score();
            if probcut.abs() > 2500 {
                continue 'aaaaa;
            }

            // let mut max_loop = 5;
            let outcome = loop {
                stm.ensure_movegen();
                let outcome = stm.game_outcome();
                if outcome != -1 {
                    break outcome;
                }
                let outcome = game.should_adjudicate(&adj_draw);
                if outcome != -1 {
                    DRAW_ADJS.fetch_add(1, Relaxed);
                    break outcome;
                }
                let outcome = game.should_win(&adj_win);
                if outcome != -1 {
                    WIN_ADJS.fetch_add(1, Relaxed);
                    break outcome;
                }

                let _ = stm.search();
                // let mut mov = engine1.search();
                // let mut score = engine1.statis.best_score();
                let &(mut mov, mut score) = stm
                    .movescores
                    .iter()
                    .reduce(|acc, ms| if ms.1 > acc.1 { ms } else { acc })
                    .unwrap();

                // not clear why this happens
                // just gonna try and do a re-search, see what happens
                if stm.movescores.size() == 0 {
                    let mov = stm.search();
                    eprintln!("found move {} at score {}", mov, stm.statis.best_score());
                    eprintln!("{}", stm.get_board());
                    eprintln!("Player: {:?}", stm.get_board().player);
                    eprintln!("White castle: {}", stm.get_board().white_castle);
                    eprintln!("Black castle: {}", stm.get_board().black_castle);
                    eprintln!("En passant square: \n{}", stm.get_board().enp_square);

                    if stm.movescores.size() == 0 {
                        eprintln!("triggered size fail");
                        let mut move_list = DefaultMoveList::new();
                        stm.ensure_movegen();
                        // engine2.ensure_movegen();
                        stm.get_movegen()
                            .unwrap()
                            .generate_moves(stm.get_board(), &mut move_list);
                        eprintln!("{}", &move_list);
                        continue 'aaaaa;
                    }
                }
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

                const DO_BLUNDER: bool = false;
                remain_plies -= 1;
                if DO_BLUNDER && remain_plies <= 0
                //.
                // && score.abs() < 550
                //.
                {
                    // remain_plies = 3 + next(&mut seed) % 4;
                    remain_plies = 5;
                    let mut quiet = stm.topn_quiet(10);
                    if quiet.is_none() {
                        // maybe we got unlucky, try again
                        quiet = stm.topn_quiet(10);
                    }

                    match quiet {
                        None => {
                            BLUNDER_FAIL.fetch_add(1, Relaxed);
                            ()
                        }
                        Some(s) => {
                            stm.set_search_only(s);
                            stm.add_softnodes(&softnodes).unwrap();
                            stm.add_hardnodes(&hardnodes).unwrap();
                            let _ = stm.search();
                            stm.clear_search_only();
                            let (bmov, bscore) = *stm
                                .movescores
                                .iter()
                                .reduce(|acc, ms| if ms.1 > acc.1 { ms } else { acc })
                                .unwrap();
                            // let bmov = engine1.search();
                            // let bscore = engine1.statis.best_score();
                            if bscore + 350 >= score {
                                mov = bmov;
                                score = bscore;
                                BLUNDER_SUCC.fetch_add(1, Relaxed);
                            } else {
                                BLUNDER_FAIL.fetch_add(1, Relaxed);
                            }
                        }
                    }
                }

                // maybe tt move illegal or smth? Try a re-search?
                stm.ensure_movegen();
                let mg = MoveGen::new(stm.get_board());
                if !is_legal(&mg, stm.get_board(), mov) {
                    // just in case it's something truly strange so we don't permastall thread
                    eprint!("triggered illegal fail. move? {} tt? ", mov,);
                    let mut o = String::new();
                    match stm.tt.get(stm.get_board().hash) {
                        None => o += "no move",
                        Some(s) => write!(&mut o, "{}", s.best_move).unwrap(),
                    };
                    eprintln!("{}", o);
                    continue 'aaaaa;
                }
                {
                    let mut move_list = DefaultMoveList::new();
                    stm.ensure_movegen();
                    // engine2.ensure_movegen();
                    stm.get_movegen()
                        .unwrap()
                        .generate_moves(stm.get_board(), &mut move_list);
                    if !move_list.contains(mov) {
                        eprintln!("triggered containment fail");
                        continue 'aaaaa;
                    }
                }
                stm.make_move(mov);
                // nstm.make_move(mov);
                game.add_ms(mov, score as i16);
                // mem::swap(&mut stm, &mut nstm);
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
        let tf = game.format(&mut v);
        match tf {
            Ok(()) => (),
            Err(s) => {
                eprintln!("\nformatting game failed... for some reason. {:?}", s);
                return Ok(());
            }
        }

        self.out_writer.write_all(v.as_ref())?;
        Ok(())
    }
}
