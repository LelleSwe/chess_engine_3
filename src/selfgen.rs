use core::clone::Clone;
use core::convert::From;
use core::time::Duration;
use core::{error::Error, iter::Iterator};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::panic::AssertUnwindSafe;
use std::panic::catch_unwind;
use std::sync::{Arc, Mutex};
use std::thread::{self, sleep};
use std::time::Instant;

use crate::movegen::MoveGen;
use crate::moves::DefaultMoveList;
use crate::search::CHECKMATE;
use crate::zobrist::next;
use crate::{
    bitboard::Bitboard,
    board::{Board, Piece, Player, Square},
    engine::Engine,
    moves::Move,
};

pub struct Game {
    init: Board,
    movescores: Vec<(Move, i16)>,
    outcome: u8,
    pub uho_idx: usize,
    score: i16,
}

impl Game {
    pub fn new(board: Board, idx: usize) -> Self {
        Self {
            init: board,
            movescores: Vec::new(),
            outcome: 0,
            uho_idx: idx,
            score: 0,
        }
    }

    pub fn set_score(&mut self, score: i16) {
        self.score = score
    }

    pub fn add_ms(&mut self, mov: Move, score: i16) {
        if mov == Move::null() {
            panic!("tried to add a null move!");
        }

        let mut sign = if self.init.player == Player::White {
            1
        } else {
            -1
        };
        sign *= 1 - 2 * (self.movescores.len() % 2) as i16;

        self.movescores.push((mov, sign * score))
    }

    /// 0 black, 1 draw, 2 white
    pub fn set_winner(&mut self, win: u8) {
        assert!(win < 3);
        self.outcome = win
    }

    pub fn format(&self, buf: &mut Vec<u8>) {
        use Piece::*;
        use Square::*;
        // init bitboard
        let bb = self.init.get_all().0.to_le_bytes();
        buf.extend(bb);

        // init pieces
        let mut bb = self.init.get_all().into_iter();
        let mut write = 0;
        for i in 0..32 {
            write >>= 4;
            if let Some(b) = bb.next() {
                let sq = Square::from(b);
                let bb = Bitboard::from(sq);
                let pc = self.init.get_piece(bb);
                let mut wpc = pc as u8 - 1;
                if pc == Rook {
                    let white = self.init.white_castle;
                    let black = self.init.black_castle;
                    if sq == A1 && white.has_long() {
                        wpc = 6;
                    }
                    if sq == H1 && white.has_short() {
                        wpc = 6;
                    }
                    if sq == A8 && black.has_long() {
                        wpc = 6;
                    }
                    if sq == H8 && black.has_short() {
                        wpc = 6;
                    }
                    // eprintln!("wpc? {} sq? {} white? {} black? {}", wpc, sq, white, black);
                }
                write |= wpc << 4;
                let black = bool::from(bb & self.init.black_combined) as u8;
                write |= black << (3 + 4);
            }

            if i % 2 == 1 {
                buf.push(write);
                write = 0
            }
        }
        // en passant and side to move
        let enp = self.init.enp_square.bitscan_lsb() as u8;
        let stm = if self.init.player == Player::White {
            0
        } else {
            1
        };
        buf.push(stm << 7 | enp);

        // half move clock
        buf.push(self.init.move50 as u8);

        // full move, I don't support this so yeah 0
        buf.extend([0 as u8; 2]);

        // initial score
        buf.extend(self.score.to_le_bytes());

        // winner. 0 black, 1 draw, 2 white
        buf.push(self.outcome);

        // unused
        buf.push(0);

        // moves
        let mut board = self.init.clone();
        for &(mov, score) in &self.movescores {
            let from_sq = mov.from_sq();
            let from_bb = Bitboard::from(from_sq);
            let mut to_sq = mov.to_sq();
            let to_bb = Bitboard::from(to_sq);
            let promotion = mov.promotion();

            let mut move_type = 0;
            if board.get_piece(from_bb) == Pawn && to_bb == board.enp_square {
                move_type = 1;
            }
            if board.get_piece(from_bb) == King
                && (
                    //.
                    (from_sq == E1 && (to_sq == G1 || to_sq == C1))
                        || (from_sq == E8 && (to_sq == G8 || to_sq == C8))
                    //.
                )
            {
                move_type = 2;
                if to_sq == G1 {
                    to_sq = H1
                }
                if to_sq == C1 {
                    to_sq = A1
                }
                if to_sq == G8 {
                    to_sq = H8
                }
                if to_sq == C8 {
                    to_sq = A8
                }
            }
            if promotion != NoPiece {
                move_type = 3;
            }

            let mut out = 0;
            out |= move_type;

            out <<= 2;
            out |= if move_type == 3 {
                promotion as u16 - 2
            } else {
                0
            };

            out <<= 6;
            out |= to_sq as u16;

            out <<= 6;
            out |= from_sq as u16;

            buf.extend(out.to_le_bytes());
            buf.extend(score.to_le_bytes());

            board.make_move(mov);
        }

        // null delimiter
        buf.extend(&[0; 4]);
    }
}

pub struct SelfGen {
    pub open_seeds: Vec<u64>,
    pub shared: Arc<Mutex<Shared>>,
}

pub struct Shared {
    pub open_list: Vec<String>,
    pub seen_positions: usize,
    pub seen_games: usize,
    pub target_poss: usize,
    pub out_writer: BufWriter<File>,
}

// // eh probably good enough. No reuse at least
// fn next(seed: &mut u64, abn: (u64, u64, u64)) -> u64{
//     *seed = (abn.0**seed + abn.1) % abn.2;
//     *seed
//
// }

impl SelfGen {
    pub fn new(out: &str, opening: &str, seeds: Vec<&str>) -> Result<Self, Box<dyn Error>> {
        let out_file = OpenOptions::new().append(true).create(true).open(out)?;
        let in_file = OpenOptions::new().read(true).open(opening)?;
        let seed = seeds
            .iter()
            .map(|seed| u64::from_str_radix(seed, 10).unwrap())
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
            open_seeds: seed,
            shared: Arc::new(Mutex::new(shared)),
        })
    }

    pub fn get_opening(open_list: &Vec<String>, idx: usize) -> Board {
        Board::from_fen(open_list[idx].trim())
    }

    pub fn run(&mut self, target_poss: &str, softnodes: &str, hardnodes: &str) {
        let target = usize::from_str_radix(target_poss, 10).unwrap();
        {
            let mut shar = self.shared.lock().unwrap();
            shar.target_poss = target;
        }

        let mut workers = Vec::new();
        for &seed in &self.open_seeds {
            let shared = Arc::clone(&self.shared);
            let soft = softnodes.to_owned();
            let hard = hardnodes.to_owned();

            let builder = thread::Builder::new().stack_size(32 * 1024 * 1024); // 32 MiB
            let knegare = builder.spawn(move || {
                let mut engine = Box::new(Engine::new());
                engine.set_tt_size(16);
                Self::worker_run(shared, engine, seed, soft, hard);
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
                "\r[{}] seen {} / {} positions, {} games, {} pos/s, {} left                                    ",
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
        mut engine: Box<Engine>,
        seed: u64,
        softnodes: String,
        hardnodes: String,
    ) {
        let mut seed = [seed, 321];
        let mut remain_plies = 1;
        engine.suppress_print = true;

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
            engine.new_game();
            let mut game = Game::new(board.clone(), uho_idx);
            engine.set_board(board);

            // init random
            for _ in 0..8 + next(&mut seed) % 2 {
                // engine.add_depth("1").unwrap();
                let _ = engine.search();
                if engine.movescores.size() == 0 {
                    continue 'aaaaa;
                }
                let idx = next(&mut seed) as usize % engine.movescores.size();
                let (mov, score) = engine.movescores[idx];
                if score.abs() > 500 {
                    continue 'aaaaa;
                }

                game.add_ms(mov, score);
                engine.make_move(mov);
                // engine.make_random();
            }

            let mut best_score = 0;
            let mut best_move = Move::null();
            loop {
                engine.add_softnodes(&softnodes).unwrap();
                engine.add_hardnodes(&hardnodes).unwrap();
                let _ = engine.search();
                engine.movescores.sort_unstable_by_key(|e| -e.1);
                if engine.movescores.size() == 0 {
                    break;
                }
                let (mov, score) = engine.movescores[0];
                // if score.abs() >= 2500 {
                //     best_move = mov;
                //     best_score = score;
                //     break;
                // }
                // eprintln!("{}", engine.movescores);
                if mov == Move::null() || engine.movescores.size() == 0 {
                    break;
                }
                best_move = mov;
                best_score = score;
                // best_score = engine.movescores.iter().map(|e| e.1).max().unwrap();
                assert!(engine.movescores.contains(&(best_move, best_score)));

                remain_plies -= 1;
                let (mov, score) = if remain_plies == 0 {
                    engine.movescores.sort_unstable_by_key(|e| -e.1);
                    let idx = (1 + next(&mut seed) as usize % 4).min(engine.movescores.size() - 1);
                    remain_plies = 1 + next(&mut seed) % 3;
                    engine.movescores[idx]
                } else {
                    engine.movescores[0]
                };
                let mut deflist = DefaultMoveList::new();
                engine.ensure_movegen();
                engine
                    .get_movegen()
                    .unwrap()
                    .generate_moves(engine.get_board(), &mut deflist);
                // I can not tell you why the fuck this happens
                // but once in like every 5m positions it does
                // for some reason
                if !deflist.contains(mov) {
                    continue 'aaaaa;
                }
                let to_pc = engine.get_board().get_piece(Bitboard::from(mov.to_sq()));
                assert_ne!(to_pc, Piece::King);
                game.add_ms(mov, score);
                match catch_unwind(AssertUnwindSafe(|| engine.make_move(mov))) {
                    Ok(_) => (),
                    Err(_) => {
                        if score == CHECKMATE as i16 + 1 {}

                        let bd = engine.get_board();
                        eprintln!("{}", bd);
                        eprintln!("{}", mov);
                        eprintln!(
                            "from {} to {}",
                            bd.get_piece(Bitboard::from(mov.from_sq())),
                            bd.get_piece(Bitboard::from(mov.to_sq()))
                        );
                        panic!("yes?");
                    }
                };
            }
            if best_move == Move::null() {
                eprintln!("I love this shit");
                continue;
            }
            if best_score != 0
                && !MoveGen::in_check(engine.get_board())
                && engine.movescores.size() == 0
            {
                // eprintln!("stalemate best score not 0, {}", best_score);
                best_score = 0;
            }

            // hacky as hell detector but what do I know
            let mut winner = match (best_score <= -30000, best_score == 0, best_score >= 30000) {
                (true, _, _) => 0,
                (_, true, _) => 1,
                (_, _, true) => 2,
                _ => {
                    // don't know why this happens, but we just skip ig
                    continue 'aaaaa;
                    eprintln!("wtf {}\n{}", best_score, engine.get_board());
                    eprintln!("seed: {}", game.uho_idx);
                    let mut wtf = DefaultMoveList::new();
                    engine.moves.iter().for_each(|&e| wtf.arr.push(e));
                    eprintln!("moves: {}", wtf);
                    let mut wtf = DefaultMoveList::new();
                    engine
                        .get_movegen()
                        .unwrap()
                        .generate_moves(engine.get_board(), &mut wtf);
                    eprintln!("legal moves: {}", wtf);
                    unreachable!()
                }
            };
            if engine.get_board().player == Player::Black {
                winner = 2 - winner;
            }
            game.set_winner(winner);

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
        game.format(&mut v);

        self.out_writer.write_all(v.as_ref())?;
        Ok(())
    }
}
