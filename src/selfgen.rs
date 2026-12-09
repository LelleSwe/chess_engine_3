use core::clone::Clone;
use core::convert::From;
use core::iter::{self};
use core::random::Rng;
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
use crate::movegen::MoveGen;
use crate::moves::{DefaultMoveList, MoveList};
use crate::search::CHECKMATE;
use crate::zobrist::next;
use crate::{
    bitboard::Bitboard,
    board::{Board, Piece, Player, Square},
    engine::Engine,
    moves::Move,
};

#[derive(PartialEq, Eq, Debug)]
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

    pub fn format(&self, buf: &mut Vec<u8>) -> Result<(), ()> {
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
        // actually 1, because that's more common for initial full move
        // also (1, 0) instead of (0, 1) because little endian
        buf.extend([1, 0]);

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

            if catch_unwind(AssertUnwindSafe(|| {
                board.make_move(mov);
            }))
            .is_err()
            {
                return Err(());
            };
        }

        // null delimiter
        buf.extend(&[0; 4]);
        Ok(())
    }

    pub fn from_bytes(stream: &[u8]) -> Result<(Self, usize), Box<dyn Error>> {
        use Piece::*;
        use Player::*;
        use Square::*;
        let mut stream = stream;
        let mut idx = 0;
        macro_rules! get {
            ($n: literal) => {{
                let (ret, new_stream) =
                    stream.split_first_chunk::<$n>().ok_or("stream too short")?;
                stream = new_stream;
                idx += $n;
                *ret
            }};
        }
        macro_rules! require {
            ($cond:expr) => {
                if $cond { Ok(()) } else { let err: Box<dyn Error> =  stringify!(file!():(line!()) condition failed).to_owned().into();Err(err) }
            };
        }
        let mut board = Board::get_empty();

        let tot_bb = u64::from_le_bytes(get!(8));
        require!(tot_bb.count_ones() <= 32)?;
        let mut tot_bb = Bitboard(tot_bb).into_iter();
        for _ in 0..16 {
            let pc1pc2 = u8::from_le_bytes(get!(1));
            let pc1 = pc1pc2 & 0b1111;
            let pc2 = pc1pc2 >> 4;
            let pcs = [pc1, pc2];
            for (&pc, bb) in pcs.iter().zip(tot_bb.by_ref()) {
                let mut pc = pc;

                let stm = if pc >> 3 == 1 { Black } else { White };
                pc &= 0b111;
                require!(pc != 0b111)?;
                let sq = bb.to_sq();
                let pt = Piece::from(if pc == 6 {
                    if sq == A1 {
                        board.white_castle.add_long();
                    }
                    if sq == H1 {
                        board.white_castle.add_short();
                    }
                    if sq == A8 {
                        board.black_castle.add_long();
                    }
                    if sq == H8 {
                        board.black_castle.add_short();
                    }

                    pc - 2
                } else {
                    pc + 1
                });
                board.flip_piece(stm, pt, bb);
            }
        }

        let stmps = u8::from_le_bytes(get!(1));
        let stm = if stmps >> 7 == 1 { Black } else { White };
        board.player = stm;
        let ps = stmps & 0b1111111;
        require!(ps <= 64)?;
        if ps != 64 {
            let bb = Square::from(ps).to_bb();
            board.enp_square = bb;
            board.hash.flip_enp(bb);
        }

        let hm = u8::from_le_bytes(get!(1));
        board.move50 = hm as usize;

        let _fm = u16::from_le_bytes(get!(2));

        let score = i16::from_le_bytes(get!(2));

        let win = u8::from_le_bytes(get!(1));
        require!(win < 3)?;

        let _unused = u8::from_le_bytes(get!(1));

        board.regen_hash();
        let mut game = Game::new(board, 0);
        game.set_score(score);
        game.set_winner(win);

        let mut board = game.init.clone();
        let mut neg = 1 - 2 * (board.player == Black) as i16;

        loop {
            let mov = u16::from_le_bytes(get!(2));
            let score = neg * i16::from_le_bytes(get!(2));
            neg *= -1;
            if mov == 0 && score == 0 {
                break;
            }

            let from = Square::from(mov as u8 & 0b111111);
            let mut to = Square::from((mov >> 6) as u8 & 0b111111);
            require!(from != to)?;
            let promotion = {
                if mov >> 14 == 3 {
                    let t = (mov >> 12) & 2;
                    Piece::from(t as u8 + 2)
                } else {
                    NoPiece
                }
            };
            let mpc = board.get_piece(from.to_bb());
            if mpc == King {
                if from == E1 && to == A1 {
                    to = C1
                }
                if from == E1 && to == H1 {
                    to = G1
                }
                if from == E8 && to == A8 {
                    to = C8
                }
                if from == E8 && to == H8 {
                    to = G8
                }
            }
            let mov = Move::newp(from, to, promotion);
            game.add_ms(mov, score);
            eprintln!("mov {}\nboard\n{}", mov, board);
            board.make_move(mov);
        }

        Ok((game, idx))
    }

    pub fn should_adjudicate(&self, adj_draw: &Option<(i32, i32, i32)>) -> i32 {
        if let Some((minimum, successive, bound)) = *adj_draw {
            let mut count = 0;
            for (_, score) in self.movescores.iter().skip(minimum as usize).rev() {
                if score.abs() <= bound as i16 {
                    count += 1;
                } else {
                    count = 0;
                }
                if count >= successive {
                    return 1;
                }
            }
        }
        -1
    }

    pub fn should_win(&self, adj_win: &Option<(i32, i32, i32)>) -> i32 {
        if let Some((minimum, successive, bound)) = *adj_win {
            let mut count = 0;
            for (_, score) in self.movescores.iter().skip(minimum as usize).rev() {
                if score.abs() >= bound as i16 {
                    count += 1;
                } else {
                    count = 0;
                }
                if count >= successive {
                    let white = self.init.player == Player::White;
                    if white && self.movescores.len() % 2 == 0 {
                        return 2;
                    } else {
                        return 0;
                    }
                }
            }
        }
        -1
    }

    pub fn should_draw_win(
        &self,
        adj_draw: &Option<(i32, i32, i32)>,
        adj_win: &Option<(i32, i32, i32)>,
    ) -> i32 {
        let mut ret = self.should_adjudicate(adj_draw);
        if ret == -1 {
            ret = self.should_win(adj_win);
        }
        ret
    }
}

// fuck you we doing inline tests now
#[test]
pub fn test_loop() {
    for _ in 0..100 {
        let mut engine = Engine::new();

        let mut game = Game::new(engine.get_board().clone(), 0);
        game.set_score(engine.neval() as i16);
        for _ in 0..8 {
            if engine.game_outcome() != -1 {
                break;
            }
            let mov = engine.get_random();
            eprintln!("what {}", mov);
            engine.make_move(mov);
            let score = engine.neval() as i16;
            game.add_ms(mov, score);
        }

        let mut buf = Vec::new();
        game.format(&mut buf).unwrap();

        let recon = Game::from_bytes(buf.as_ref()).unwrap().0;
        assert_eq!(game, recon);
    }
}

#[test]
pub fn test_simple_format() {
    use Square::*;
    let board = Board::default();
    let moves = [Move::new(A2, A4), Move::new(E7, E5), Move::new(B1, C3)];

    let mut game = Game::new(board, 0);
    game.set_winner(2);
    for (i, &mov) in moves.iter().enumerate() {
        let score = 551 * if i % 2 == 1 { -1 } else { 1 };
        game.add_ms(mov, score);
    }

    let mut buf = Vec::new();
    game.format(&mut buf).unwrap();
    let out = buf.as_slice().iter().fold(String::new(), |mut acc, e| {
        use std::fmt::Write;
        write!(acc, "{:02x}", e).unwrap();
        acc
    });

    assert_eq!(
        &out,
        "ffff00000000ffff1642256100000000888888889ecaade9400001000000020008062702340927028104270200000000"
    );
    eprintln!("{}", out)
}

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
fn next_seed(seed: &mut u64, abn: (u64, u64, u64)) -> u64 {
    *seed = ((abn.0 as u128 * *seed as u128 + abn.1 as u128) % abn.2 as u128) as u64;
    *seed
}
const ABN: (u64, u64, u64) = (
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
        let mut remain_plies = 1;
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
            for _ in 0..8 + next(&mut seed) % 2 {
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

                let static_score = eval(engine1.get_movegen().unwrap(), engine1.get_board());
                if static_score.abs() > 1300 {
                    continue 'aaaaa;
                }

                match catch_unwind(AssertUnwindSafe(|| engine1.make_move(mov))) {
                    Err(_) => continue 'aaaaa,
                    Ok(_) => (),
                };
                game.add_ms(mov, 0);
                // engine2.make_move(mov);
            }

            let mut best_score = 0;
            let mut best_move = Move::null();
            let outcome = loop {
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
                if engine1.movescores.size() == 0 {
                    // eprintln!("triggered size fail");
                    continue 'aaaaa;
                }
                remain_plies -= 1;
                // let (mov, score) = if remain_plies == 0 {
                //     engine1.movescores.sort_unstable_by_key(|e| -e.1);
                //     let idx = (1 + next(&mut seed) as usize % 4).min(engine1.movescores.size() - 1);
                //     remain_plies = 2 + next(&mut seed) % 3;
                //     engine1.movescores[idx]
                // } else {
                //     engine1.movescores[0]
                // };
                let (mov, score) = engine1.movescores[0];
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
                        // eprintln!("triggered containment fail");
                        continue 'aaaaa;
                    }
                }

                // engine1.make_move(mov);
                match catch_unwind(AssertUnwindSafe(|| engine1.make_move(mov))) {
                    Err(_) => continue 'aaaaa,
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
