use core::clone::Clone;
use core::cmp::Ord;
use core::convert::From;
use core::fmt::{self, Display, Write};
use core::iter::from_fn;
use core::sync::atomic::{AtomicU64, Ordering};
use core::{error::Error, iter::Iterator};
use std::collections::HashSet;
use std::fs;
use std::panic::AssertUnwindSafe;
use std::panic::catch_unwind;
use std::time::Instant;

use crate::movegen::MoveGen;
use crate::moves::DefaultMoveList;
use crate::zobrist::{IdHash, Zobrist};
use crate::{
    bitboard::Bitboard,
    board::{Board, Piece, Player, Square},
    moves::Move,
};

#[cfg(test)]
use crate::engine::Engine;

#[derive(PartialEq, Eq, Debug)]
pub struct Game {
    init: Board,
    pub movescores: Vec<(Move, i16)>,
    pub outcome: u8,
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
        let mut write: u8 = 0;
        for i in 0..32 {
            write >>= 4;
            if let Some(b) = bb.next() {
                let sq = Square::from(b);
                let bb = Bitboard::from(sq);
                let pc = self.init.get_piece(bb);
                assert!(pc != NoPiece);
                let mut wpc = pc as u8;
                assert!(wpc < 6);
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
                let black = bool::from(bb & self.init.black_combined) as u8;
                assert!(black == 0 || black == 1);
                write |= (wpc | black << 3) << 4;
            }

            if i % 2 == 1 {
                buf.push(write);
                write = 0
            }
        }
        // en passant and side to move
        let enp = self.init.enp_square.bitscan_lsb() as u8;
        assert!(enp <= 64, "en passant goofy? {}", enp);
        let stm = if self.init.player == Player::White {
            0
        } else {
            1
        };
        buf.push(stm << 7 | enp);

        // half move clock
        buf.push(self.init.move50 as u8);

        // full move, I _do_ support this now
        buf.extend(self.init.fmove.to_le_bytes());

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
                promotion as u16 - 1
            } else {
                0
            };

            out <<= 6;
            out |= to_sq as u16;

            out <<= 6;
            out |= from_sq as u16;

            buf.extend(out.to_le_bytes());
            buf.extend(score.to_le_bytes());

            // still don't know how this is possible.
            // I only add moves if they were played by the engine inside search
            // and that also had the catch thingy, so if it passed one play filter
            // why would it fail here?
            // I wonder if I have some horrible unsafe ub somewhere
            // though it feels like that should've caused all kinds of issues already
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
                if $cond {
                    Ok(())
                } else {
                    let err: Box<dyn Error> = format!("{}:{}  condition failed: {}", file!(), line!(), stringify!($cond)).to_owned().into();
                    Err(err)
                }

            };
            ($cond:expr $(, $errprint:expr )+) => {
                if $cond {
                    Ok(())
                } else {
                    let mut errstr = format!("{}:{}  condition failed: {}", file!(), (line!()), stringify!($cond));
                    errstr += &format_args!($($errprint  ),*).to_string();
                    let err: Box<dyn Error> = errstr.to_owned().into();
                    Err(err)
                }};

        }
        let mut board = Board::get_empty();

        let tot_bb = u64::from_le_bytes(get!(8));
        require!(
            tot_bb.count_ones() <= 32,
            "\n{}\n{}",
            Bitboard(tot_bb),
            tot_bb.count_ones()
        )?;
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

                    pc - 3
                } else {
                    pc
                });
                board.flip_piece(stm, pt, bb);
            }
        }

        let stmps = u8::from_le_bytes(get!(1));
        let stm = if stmps >> 7 == 1 { Black } else { White };
        board.player = stm;
        let ps = stmps & 0b1111111;
        require!(ps <= 64, "\n{:b}", ps)?;
        if ps != 64 {
            let bb = Square::from(ps).to_bb();
            board.enp_square = bb;
            board.hash.flip_enp(bb);
        }

        let hm = u8::from_le_bytes(get!(1));
        board.move50 = hm as u16;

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
                    let t = (mov >> 12) & 3;
                    Piece::from(t as u8 + 1)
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
            // eprintln!("mov {}\nboard\n{}", mov, board);
            board.make_move(mov);
        }

        Ok((game, idx))
    }

    pub fn moves(&self) -> impl Iterator<Item = Move> {
        self.movescores.iter().map(|e| e.0)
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
                    let ordered = if self.init.player == Player::White {
                        2
                    } else {
                        0
                    };
                    if self.movescores.len() % 2 == 0 {
                        return ordered;
                    } else {
                        return 2 - ordered;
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

impl Display for Game {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.init.to_fen(f)?;
        f.write_char(' ')?;

        for (i, &(mv, _)) in self.movescores.iter().enumerate() {
            if i != self.movescores.len() - 1 {
                write!(f, "{} ", mv)?;
            } else {
                write!(f, "{}", mv)?;
            }
        }
        Ok(())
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
        assert_eq!(game.init.hash, recon.init.hash);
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

const MAX_SCORE: i32 = 5_000;
const BUCKET_RANGE: i32 = 100;
const BUCKETS: usize = ((2 * MAX_SCORE) / BUCKET_RANGE) as usize + 1;
pub struct VFStat {
    file: Vec<u8>,
    // if we're gonna be looking at hundred+ millions of positions, I would worry about 64bit
    // zobrists having hash collisions.
    // Although at that scale I might have to swap for a stable bloom filter or smth
    // to fit in memory, so probably fine anyway
    dupes_map: HashSet<Zobrist, IdHash>,
    dupe_count: u64,
    wins: u64,
    draws: u64,
    losses: u64,
    games: u64,
    score_dist: [usize; BUCKETS],
    score_over_game: Vec<Vec<i16>>,
}

const PRINT_GAMES: bool = false;
const RANDOM_FEN: bool = false;
static ILLEGAL_MOVES: AtomicU64 = AtomicU64::new(0);
static MALFORMED_GAMES: AtomicU64 = AtomicU64::new(0);
impl VFStat {
    pub fn new(path: &str) -> Self {
        Self {
            file: fs::read(path).unwrap(),
            dupes_map: HashSet::with_hasher(IdHash::new()),
            dupe_count: 0,
            wins: 0,
            draws: 0,
            losses: 0,
            games: 0,
            score_dist: [0; BUCKETS],
            score_over_game: Vec::new(),
        }
    }

    pub fn collect(&mut self, stream: impl Iterator<Item = (i16, u8, bool, Zobrist)>) {
        let mut pulled_games = 0;
        for (score, wdl, newgame, hash) in stream {
            match wdl {
                0 => self.losses += 1,
                1 => self.draws += 1,
                2 => self.wins += 1,
                _ => panic!("invalid win/loss found"),
            }

            if self.dupes_map.contains(&hash) {
                self.dupe_count += 1;
            }
            self.dupes_map.insert(hash);

            if newgame {
                self.games += 1;
                pulled_games += 1;
                if pulled_games < 10 {
                    self.score_over_game.push(Vec::new());
                }
            }

            if pulled_games < 10 {
                let idx = self.score_over_game.len() - 1;
                self.score_over_game[idx].push(score as i16);
            }
            let score = (score as i32).clamp(-MAX_SCORE, MAX_SCORE) + MAX_SCORE;
            self.score_dist[(score / BUCKET_RANGE) as usize] += 1;
        }
    }

    pub fn stream(file: &[u8]) -> impl Iterator<Item = (i16, u8, bool, Zobrist)> {
        // let mut streamer: &[u8] = self.file.as_ref();
        let mut streamer = file;
        let init_len = streamer.len();
        let mut current: Option<Game> = None;
        let mut board = Board::get_empty();
        let mut wtf = None;
        let mut idx = 0;
        let mut pulled_games = 0;
        let mut pulled_pos: u64 = 0;

        let mut start = Instant::now();

        from_fn(move || {
            'a: loop {
                // eprintln!("{}", streamer.len());
                let now = Instant::now();
                if (now - start).as_secs() >= 1 {
                    let covered = init_len - streamer.len();
                    let percent = (covered * 100) / init_len;
                    println!("covered {} / {} bytes, {:02}%", covered, init_len, percent);
                    start = now;
                }
                if RANDOM_FEN && pulled_pos % 65536 == 0 && pulled_pos / 65536 < 51 {
                    let mut out = String::new();
                    board.to_fen(&mut out).unwrap();
                    println!("{}", out);
                }
                if streamer.len() == 0 && current.is_none() {
                    return None;
                }
                if wtf.is_none() {
                    let potgame = Game::from_bytes(streamer);
                    let (game, adv) = match potgame {
                        Ok(s) => s,
                        Err(s) => {
                            eprintln!("Malformed vf game!");
                            eprintln!("  game {}, problem: {}", pulled_games, s);

                            MALFORMED_GAMES.fetch_add(1, Ordering::Relaxed);
                            // continue 'a;
                            return None;
                        }
                    };
                    if PRINT_GAMES && pulled_games < 10 {
                        // println!("{}", game);
                    }
                    streamer = &streamer[adv..];
                    current = Some(game);
                    let g = current.as_ref().unwrap();
                    wtf = Some(current.as_ref().unwrap().movescores.clone());
                    idx = 0;
                    // moves = Some(wtf.unwrap().iter().map(|e| e.0));
                    board = g.init.clone();
                    pulled_pos += 1;
                    return Some((g.score, g.outcome, true, g.init.hash));
                }

                if wtf.is_some()
                    && let Some(&(mov, score)) = wtf.as_ref().unwrap().get(idx)
                {
                    if PRINT_GAMES && pulled_games < 5 && current.is_some() {
                        let mut out = String::new();
                        board.to_fen(&mut out).unwrap();
                        // if score.abs() > 30_000 {
                        println!("{} ({})", out, score);
                        // }
                    }
                    let mut ml = DefaultMoveList::new();
                    let mg = MoveGen::new(&board);
                    mg.generate_moves(&board, &mut ml);
                    if !ml.contains(mov) {
                        let mut out = String::new();
                        board.to_fen(&mut out).unwrap();
                        println!("illegal move! position {}\nmove {} idx {}", out, mov, idx);
                        ILLEGAL_MOVES.fetch_add(1, Ordering::Relaxed);
                        // continue 'a;
                        // return None;
                    }
                    idx += 1;
                    board.make_move(mov);
                    let outcome = current.as_ref().unwrap().outcome;
                    if idx >= wtf.as_ref().unwrap().len() {
                        wtf = None;
                        current = None;
                        idx = 0;
                        pulled_games += 1;
                    }
                    pulled_pos += 1;
                    return Some((score, outcome, false, board.hash));
                }
                return None;
            }
        })
    }

    pub fn count(&mut self) {
        let mut vec2 = Vec::new();
        // now we're thinking with hacky portals :clueless:
        std::mem::swap(&mut vec2, &mut self.file);
        self.collect(Self::stream(vec2.as_ref()));
        std::mem::swap(&mut vec2, &mut self.file);

        let total = self.dupes_map.len() as u64 + self.dupe_count;
        let percent = |part, tot| (100 * part) / tot;

        let illegal = ILLEGAL_MOVES.load(Ordering::Relaxed);
        let malformed = MALFORMED_GAMES.load(Ordering::Relaxed);
        println!("illegal moves played {}", illegal);
        println!("malformed games found {}", malformed);

        println!("finished reading!");
        println!("Total positions: {}", total);
        println!(
            "Duplicate positions: {}, {}%",
            self.dupe_count,
            percent(self.dupe_count, total)
        );
        println!("Total games: {}", self.games);
        println!("Average pos/game: {:.04}", total as f32 / self.games as f32);
        println!("White wins: {}, {}%", self.wins, percent(self.wins, total));
        println!("Draws: {}, {}%", self.draws, percent(self.draws, total));
        println!(
            "Black wins: {}, {}%",
            self.losses,
            percent(self.losses, total)
        );
        println!(
            "Score distribution (from white), bounded to [{}, {}], compressed into {} range per slot",
            -MAX_SCORE, MAX_SCORE, BUCKET_RANGE
        );
        pretty_print_list(&self.score_dist);
        if PRINT_GAMES {
            println!("first 10 games+scores:");
            for scorelist in &self.score_over_game {
                pretty_print_list(scorelist);
            }
        }
    }
}

pub fn pretty_print_list<T: Display>(list: &[T]) {
    print!("[");
    for (i, l) in list.iter().enumerate() {
        print!("{}", l);
        if i != list.len() - 1 {
            print!(", ");
        }
    }
    println!("]");
}
