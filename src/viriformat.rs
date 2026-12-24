use core::alloc::Layout;
use core::clone::Clone;
use core::cmp::Ord;
use core::convert::From;
use core::fmt::{self, Display, Write as fmtWrite};
use core::hint::prefetch_read;
use core::iter::from_fn;
use core::sync::atomic::{AtomicU16, AtomicU64, AtomicUsize, Ordering};
use core::time::Duration;
use core::{error::Error, iter::Iterator};
use std::fs::{self, OpenOptions};
use std::io::{BufWriter, Write as ioWrite, stdout};
use std::sync::{Arc, Mutex};
use std::thread::{self, available_parallelism};
use std::time::Instant;
use std::{alloc, panic};

use crate::movegen::MoveGen;
use crate::moves::DefaultMoveList;
use crate::zobrist::Zobrist;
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
            board.make_move_err::<true>(mov)?;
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
                match board.flip_piece_err(stm, pt, bb) {
                    Ok(_) => (),
                    Err(_) => return Err("uh_oh".to_owned().into()),
                }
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
            board.make_move_err::<true>(mov).map_err(|_| {
                let err: Box<dyn Error> = "move making failed".to_owned().into();
                err
            })?;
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
                    if *score > 0 {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VFMode {
    Analyze,
    Validate,
    FixWdl,
    Sanitize,
}

const MAX_SCORE: i32 = 5_000;
const BUCKET_RANGE: i32 = 100;
const BUCKETS: usize = ((2 * MAX_SCORE) / BUCKET_RANGE) as usize + 1;
pub struct VFStat {
    mode: VFMode,
    file: Vec<u8>,
    out_path: Option<String>,
    forbid_multi: bool,
    // if we're gonna be looking at hundred+ millions of positions, I would worry about 64bit
    // zobrists having hash collisions.
    // Although at that scale I might have to swap for a stable bloom filter or smth
    // to fit in memory, so probably fine anyway
    // dupes_map: Arc<Mutex<HashSet<Zobrist, IdHash>>>,
    // what would you know? Got some use for the bloom filter after all.
    // not because the hashset is too big for memory, but because Mutex<HashSet>
    // is so damn slow. The lock took like 80-90% of runtime on 8 threads, but with this
    // there's no such concerns! Of course there's a (very) small false positive/negative rate now,
    // but that's probably fine. Not like we care about 1% duplicates anyway
    dupes: Arc<BloomFilter>,
    dupe_count: u64,
    total: u64,
    wins: u64,
    draws: u64,
    losses: u64,
    games: u64,
    score_dist: [u64; BUCKETS],
    score_over_game: Vec<Vec<i16>>,

    // scaling stuff
    pub fine_dist: [(u64, u64, u64); MAX_SCORE as usize * 2 + 1],
}

const PRINT_GAMES: bool = false;
// const RANDOM_FEN: bool = false;
static ILLEGAL_MOVES: AtomicU64 = AtomicU64::new(0);
static MALFORMED_GAMES: AtomicU64 = AtomicU64::new(0);
static COVERED_BYTES: AtomicUsize = AtomicUsize::new(0);
impl VFStat {
    pub fn new(in_path: &str, mode: VFMode, out_path: Option<&str>, forbid_multi: bool) -> Self {
        let file = fs::read(in_path).unwrap();
        let bloom = Arc::new(BloomFilter::new(file.len()));
        Self {
            mode: mode,
            file: file,
            out_path: out_path.map(|e| e.to_owned()),
            forbid_multi,
            // dupes_map: Arc::new(Mutex::new(HashSet::with_hasher(IdHash::new()))),
            dupes: bloom,
            dupe_count: 0,
            total: 0,
            wins: 0,
            draws: 0,
            losses: 0,
            games: 0,
            score_dist: [0; BUCKETS],
            score_over_game: Vec::new(),

            fine_dist: [(0, 0, 0); MAX_SCORE as usize * 2 + 1],
        }
    }

    // this is either genius or profoundly stupid, and I'm not sure which
    // basically, I don't know the scaling of my training data
    // so what do I do?
    // Obviously, we set absolute := (wins, draws, loss)[-MAX_SCORE, MAX_SCORE] for the data
    // and then compute wdl_list := for all (w, d, l) in absolute yield w / (w + d + l)
    // this gives white win probability for score
    // and then we kind of linear search or something for i such that wdl_list[i] = 0.5?
    // eyeball it?
    // what if none match?
    // what if several match?
    // what if wdl is horribly unbalanced and it's impossible to simply find one singular good match?
    // what if scores don't predict wdl whatsoever?
    // we'll find out!
    // oh yeah I should return 100 / x where x is the idx for 0.5. So out maps 50% win to 100cp
    //
    // update
    // what?
    // expectations: linear curve, sigmoidal curve, somewhere in between
    // reality: it's like that one graph shah called "butt crack dist", except upside down. The grand canyon itself, if you will
    // (https://discord.com/channels/435943710472011776/882956631514689597/1583945350136336535)
    //
    // next day. I realized. That. My win adjudication is broken gg
    // scores should be correct though, so it's time to write a wdl fixer thing
    //
    // adjusted the wdl signal. Looks very sigmoidal! So we can do this now
    //
    // tbh I don't know enough to factcheck deepseek that (w+d/2)/total is the right target to go after
    // but I guess I'll trust it on that. If the results seem reasonable then I guess it is
    // Weighted least squares did work fine though, the fitted curve fits well
    // and supposed bullet-matching scale is 415, which is quite close to 400, so I guess it didn't
    // hallucinate up the formula. Like I don't know this ln(p/(1-p)) thing. I think it's like the
    // derivative of the sigmoid function? Why do we compute it? I don't know!
    // Wait it's inverse of sigmoid function. That makes some more sense.
    // okay that does actually make sense. Bullet will match sigmoid(score / scale),
    // and (allegedly) assumes that this will be equal to w+d/2 probability. So by inverting
    // we get scale / score which is linear! Then least squares to leak it. We also get a small bias
    // since data isn't perfect, but it seems to be small enough that I'm just gonna approximate it
    // away when training :P
    pub fn calc_scale(&self) -> (f64, f64) {
        let mut w_mapped = [0.; MAX_SCORE as usize * 2 + 1];
        let mut d_mapped = [0.; MAX_SCORE as usize * 2 + 1];
        let mut l_mapped = [0.; MAX_SCORE as usize * 2 + 1];
        self.fine_dist
            .iter()
            .enumerate()
            .filter(|e| e.1.0 + e.1.1 + e.1.2 > 0)
            .for_each(|(i, &(w, d, l))| {
                let tot = w + d + l;
                // if tot >= 1000 {
                w_mapped[i] = (w) as f64 / tot as f64;
                d_mapped[i] = (d) as f64 / tot as f64;
                l_mapped[i] = (l) as f64 / tot as f64;
                // }
            });
        let _compressed = w_mapped
            .iter()
            .array_chunks::<5>()
            .map(|e| e.iter().map(|&&e| e).sum::<f64>() / 5.)
            // .map(|&e| e)
            .collect::<Vec<f64>>();
        // pretty_print_list(&compressed);
        let _compressed = d_mapped
            .iter()
            .array_chunks::<5>()
            .map(|e| e.iter().map(|&&e| e).sum::<f64>() / 5.)
            // .map(|&e| e)
            .collect::<Vec<f64>>();
        // pretty_print_list(&compressed);
        let _compressed = l_mapped
            .iter()
            .array_chunks::<5>()
            .map(|e| e.iter().map(|&&e| e).sum::<f64>() / 5.)
            // .map(|&e| e)
            .collect::<Vec<f64>>();
        // pretty_print_list(&compressed);

        let ps = self
            .fine_dist
            .iter()
            .filter(|&e| e.0 > 0 && e.1 + e.2 > 0)
            .map(|&(w, d, l)| {
                let tot = w + d + l;
                (w + d / 2) as f64 / tot as f64
            })
            .collect::<Vec<_>>();
        let ys = ps.iter().map(|p| f64::ln(p / (1. - p))).collect::<Vec<_>>();
        let ns = self
            .fine_dist
            .iter()
            .filter(|e| e.1 + e.2 != 0 && e.0 > 0)
            .map(|e| (e.0 + e.1 + e.2) as f64)
            .collect::<Vec<_>>();
        let ws = ns
            .iter()
            .zip(ps.iter())
            .map(|(a, b)| a * b * (1. - b))
            .collect::<Vec<_>>();
        let xs = (-MAX_SCORE..=MAX_SCORE)
            .filter(|x| {
                let w = self.fine_dist[(x + MAX_SCORE) as usize];
                w.1 + w.2 != 0 && w.0 > 0
            })
            .map(|e| e as f64)
            .collect::<Vec<_>>();
        let pre_inv = {
            let mut ret = [[0.; 2]; 2];
            for (s, w) in xs.iter().zip(ws.iter()) {
                ret[0][0] += w * s * s;
                ret[0][1] += w * s;
                ret[1][0] += w * s;
                ret[1][1] += w;
            }
            ret
        };
        let inv = {
            let det = pre_inv[0][0] * pre_inv[1][1] - pre_inv[0][1] * pre_inv[1][0];
            // println!("determinant? {}", det);
            let pre_adj = [
                [pre_inv[1][1], -pre_inv[1][0]],
                [-pre_inv[0][1], pre_inv[0][0]],
            ];
            let adj = pre_adj.map(|row| row.map(|col| col / det));
            adj
        };
        let pre_mul = {
            let mut ret = [0., 0.];
            for ((s, w), y) in xs.iter().zip(ws.iter()).zip(ys.iter()) {
                ret[0] += w * s * y;
                ret[1] += w * y;
            }
            ret
        };
        let scale = inv[0][0] * pre_mul[0] + inv[0][1] * pre_mul[1];
        let bias = inv[1][0] * pre_mul[0] + inv[1][1] * pre_mul[1];

        // let printxy = |&(x, y): &(f64, f64)| print!("({}, {:.5})", x, y);
        // let print = xs
        //     .iter()
        //     .zip(ps.iter())
        //     .map(|(a, b)| (*a, *b))
        //     .collect::<Vec<_>>();
        // pretty_print_fun(&print, printxy);
        println!("wdl scale {}, wdl bias {}", scale, bias);

        let rscale = 1. / scale;
        let rbias = -bias / scale;
        (rscale, rbias)
    }

    pub fn run(&mut self) {
        let threads: usize = if self.forbid_multi {
            1
        } else {
            let w = available_parallelism().unwrap().get() / 2;
            w.min(self.file.len() / (1 << 20)).max(1)
        };
        let mut block_size = self.file.len() / threads;
        block_size ^= block_size & 3;

        let out = self
            .out_path
            .as_ref()
            .filter(|_| self.mode == VFMode::FixWdl || self.mode == VFMode::Sanitize)
            .map(|e| {
                Arc::new(Mutex::new(BufWriter::new(
                    OpenOptions::new()
                        .write(true)
                        .truncate(true)
                        .create(true)
                        .open(e)
                        .unwrap(),
                )))
            });

        // eprintln!("block_size {}", block_size);
        // eprintln!("threads {}", threads);

        let mut wbdo = [0; 4];
        thread::scope(|spawner| {
            let mut handles = Vec::new();
            let file = &self.file;
            let flen = self.file.len();
            for i in 0..threads {
                // let dupes = self.dupes_map.clone();
                let start = block_size * i;
                let mut end = block_size * (i + 1);
                if i == threads - 1 {
                    end = flen;
                }
                let bloom = self.dupes.clone();
                // eprintln!("start {} end {}", start, end);
                let validate = self.mode == VFMode::Validate;
                let mode = self.mode;
                let out_f = out.clone();
                let thread = spawner.spawn(move || {
                    let mut scanner = VFScanner::new(start, end, bloom);

                    if mode == VFMode::FixWdl {
                        if let Some(of) = out_f {
                            scanner.fix_wdl(file, of.clone());
                        } else {
                            eprintln!("must pass out file to fixwdl")
                        }
                    } else {
                        let stream = VFScanner::stream(file, start, end, validate);
                        scanner.collect(stream);
                    }
                    // eprintln!("thread {} saw {} positions", i, scanner.total);
                    scanner
                });
                handles.push(thread);
            }
            // eprintln!("spawned threads!");

            let mut start = Instant::now();
            loop {
                let now = Instant::now();
                if (now - start).as_secs() < 1 {
                    thread::sleep(Duration::from_millis(100));
                }
                let covered = COVERED_BYTES.load(Ordering::Relaxed);
                let percent = (covered * 100) / flen;
                print!("\rcovered {} / {} bytes, {:02}%", covered, flen, percent);
                stdout().flush().unwrap();
                start = now;

                if handles.iter().all(|e| e.is_finished()) {
                    break;
                }
            }
            println!();

            for handle in handles {
                match handle.join() {
                    Err(_) => panic!("uh bad"),
                    Ok(s) => {
                        self.dupe_count += s.dupe_count;
                        self.total += s.total;
                        self.wins += s.wins;
                        self.draws += s.draws;
                        self.losses += s.losses;
                        self.games += s.games;
                        self.score_dist
                            .iter_mut()
                            .enumerate()
                            .for_each(|(i, e)| *e += s.score_dist[i]);
                        self.fine_dist.iter_mut().enumerate().for_each(|(i, e)| {
                            e.0 += s.fine_dist[i].0;
                            e.1 += s.fine_dist[i].1;
                            e.2 += s.fine_dist[i].2;
                        });

                        wbdo.iter_mut()
                            .zip(s.wbdo_fails.iter())
                            .for_each(|(a, b)| *a += b);
                    }
                }
            }
        });

        if self.mode == VFMode::FixWdl {
            println!("white fails: {}", wbdo[0]);
            println!("black fails: {}", wbdo[1]);
            println!("draw fails: {}", wbdo[2]);
            println!("was okay: {}", wbdo[3]);
        } else {
            self.report_count();
        }
    }

    pub fn report_count(&self) {
        let total = self.total;
        let percent = |part, tot| (100 * part) / tot;

        let illegal = ILLEGAL_MOVES.load(Ordering::Relaxed);
        let malformed = MALFORMED_GAMES.load(Ordering::Relaxed);
        println!("illegal moves played {}", illegal);
        println!("malformed games found {}", malformed);

        println!("finished reading!");
        println!("Total positions: {}", total);
        println!(
            "Approx duplicate positions: {}, {}%",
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

        let (scale, bias) = self.calc_scale();
        println!("data scale: {}, data bias: {}", scale, bias);
    }
}

struct VFScanner {
    start: usize,
    end: usize,
    total: u64,
    // dupes: Arc<Mutex<HashSet<Zobrist, IdHash>>>,
    dupes: Arc<BloomFilter>,
    dupe_count: u64,
    wins: u64,
    draws: u64,
    losses: u64,
    games: u64,
    score_dist: [u64; BUCKETS],
    score_over_game: Vec<Vec<i16>>,
    fine_dist: [(u64, u64, u64); MAX_SCORE as usize * 2 + 1],

    pub wbdo_fails: [u64; 4],
}

impl VFScanner {
    pub fn new(
        start: usize,
        end: usize,
        // dupes: Arc<Mutex<HashSet<Zobrist, IdHash>>>,
        dupes: Arc<BloomFilter>,
    ) -> Self {
        Self {
            start,
            end,
            total: 0,
            dupes,
            dupe_count: 0,
            wins: 0,
            draws: 0,
            losses: 0,
            games: 0,
            score_dist: [0; BUCKETS],
            score_over_game: Vec::new(),
            fine_dist: [(0, 0, 0); MAX_SCORE as usize * 2 + 1],
            wbdo_fails: [0; 4],
        }
    }

    pub fn stream(
        file: &Vec<u8>,
        start: usize,
        end: usize,
        validate: bool,
    ) -> impl Iterator<Item = (i16, u8, bool, Zobrist)> {
        // let mut streamer: &[u8] = self.file.as_ref();
        let mut game_stream = Self::stream_game(file, start, end);
        // let mut streamer = file;
        // let init_len = streamer.len();
        let mut current: Option<Game> = None;
        let mut board = Board::get_empty();
        let mut wtf = None;
        let mut idx = 0;
        let mut pulled_games = 0;
        // let mut pulled_pos: u64 = 0;

        from_fn(move || {
            loop {
                // eprintln!("{}", streamer.len());
                // if RANDOM_FEN && pulled_pos % 65536 == 0 && pulled_pos / 65536 < 51 {
                //     let mut out = String::new();
                //     board.to_fen(&mut out).unwrap();
                //     println!("{}", out);
                // }
                if current.is_none() {
                    current = game_stream.next();
                    if current.is_none() {
                        // eprintln!("no more? saw {} games", pulled_games);
                        return None;
                    }
                    let g = current.as_ref().unwrap();
                    wtf = Some(g.movescores.clone());
                    idx = 0;
                    // moves = Some(wtf.unwrap().iter().map(|e| e.0));
                    board = g.init.clone();
                    // pulled_pos += 1;
                    return Some((g.score, g.outcome, true, g.init.hash));
                }

                if wtf.as_ref().is_some_and(|e| idx >= e.len()) {
                    current = None;
                    wtf = None;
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
                    if validate {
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
                    }
                    idx += 1;
                    if board.make_move_err::<true>(mov).is_err() {
                        eprintln!("make move failed");
                        return None;
                    };

                    let outcome = current.as_ref().unwrap().outcome;
                    if idx >= wtf.as_ref().unwrap().len() {
                        current = None;
                        wtf = None;
                        idx = 0;
                        pulled_games += 1;
                    }
                    // pulled_pos += 1;
                    return Some((score, outcome, false, board.hash));
                }
                // eprintln!(
                //     " this one? game exists? {} moves exist? {} index? {} nmbr of moves? {}",
                //     current.is_some(),
                //     wtf.is_some(),
                //     idx,
                //     wtf.as_ref().unwrap().len()
                // );
                // return None;
            }
        })
    }

    pub fn stream_game(file: &Vec<u8>, start: usize, end: usize) -> impl Iterator<Item = Game> {
        // let mut streamer: &[u8] = self.file.as_ref();
        let mut streamer: &[u8] = file.as_ref();
        let mut pulled_games = 0;
        // streamer = &streamer[..];
        let mut idx = start;
        // eprintln!("start idx: {}", idx);
        while idx < end {
            if start + 2500 < idx {
                panic!("very long run detected");
            }
            // eprintln!("idx? {}", idx);
            match Game::from_bytes(&streamer[idx..]) {
                Err(_) => idx += 4,
                Ok((_, adv)) => {
                    let next = Game::from_bytes(&streamer[idx + adv..]);
                    if next.is_ok() {
                        break;
                    } else {
                        idx += 4;
                    }
                }
            }
        }
        // eprintln!(
        //     "found starter, {} after start, {} left",
        //     idx - start,
        //     end - idx
        // );
        streamer = &streamer[idx..];

        from_fn(move || {
            // eprintln!("{}", streamer.len());
            if streamer.len() == 0 || idx >= end {
                // eprintln!("streamer? {}", streamer.len());
                return None;
            }
            let potgame = Game::from_bytes(streamer);
            let (game, adv) = match potgame {
                Ok(s) => s,
                Err(s) => {
                    eprintln!("Malformed vf game!");
                    eprintln!("  game {}, problem: {}", pulled_games, s);

                    MALFORMED_GAMES.fetch_add(1, Ordering::Relaxed);
                    // panic!("yeah what");
                    // continue 'a;
                    return None;
                }
            };
            if PRINT_GAMES && pulled_games < 10 {
                // println!("{}", game);
            }
            pulled_games += 1;
            streamer = &streamer[adv..];
            idx += adv;
            COVERED_BYTES.fetch_add(adv, Ordering::Relaxed);
            return Some(game);
        })
    }

    pub fn collect(&mut self, stream: impl Iterator<Item = (i16, u8, bool, Zobrist)>) {
        let mut pulled_games = 0;
        let mut move_idx = 0;
        let mut probe_list = [0; 16];
        let mut probe_len = 0;
        for (score, wdl, newgame, hash) in stream {
            self.total += 1;
            move_idx += 1;
            match wdl {
                0 => self.losses += 1,
                1 => self.draws += 1,
                2 => self.wins += 1,
                _ => panic!("invalid win/loss found"),
            }

            probe_list[probe_len] = hash.to_u64();
            probe_len += 1;
            if probe_len == 16 {
                let amount = self.dupes.probe_insert(&probe_list, probe_len);
                probe_len = 0;
                self.dupe_count += amount;
            }
            // self.dupes.insert(hash.to_u64());

            if newgame {
                move_idx = 0;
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
            let score2 = (score as i32).clamp(-MAX_SCORE, MAX_SCORE) + MAX_SCORE;
            self.score_dist[(score2 / BUCKET_RANGE) as usize] += 1;

            if move_idx > 8 {
                let clamped = (MAX_SCORE + score as i32).clamp(0, 2 * MAX_SCORE) as usize;
                match wdl as usize {
                    0 => self.fine_dist[clamped].2 += 1,
                    1 => self.fine_dist[clamped].1 += 1,
                    2 => self.fine_dist[clamped].0 += 1,
                    _ => unreachable!(),
                }
            }
        }
        if probe_len > 0 {
            let amount = self.dupes.probe_insert(&probe_list, probe_len);
            self.dupe_count += amount;
        }
    }

    pub fn fix_wdl(&mut self, in_file: &Vec<u8>, out: Arc<Mutex<impl ioWrite>>) {
        let mut white_fails: u64 = 0;
        let mut draw_fails: u64 = 0;
        let mut black_fails: u64 = 0;
        let mut okay: u64 = 0;
        for mut game in Self::stream_game(in_file, self.start, self.end) {
            let last_score = game.movescores[game.movescores.len() - 1].1;
            if last_score > 100 && game.outcome != 2 {
                white_fails += 1;
                game.set_winner(2);
            } else if last_score < -100 && game.outcome != 0 {
                black_fails += 1;
                game.set_winner(0);
            } else if last_score < 100 && last_score > -100 && game.outcome != 1 {
                draw_fails += 1;
                game.set_winner(1);
            } else {
                okay += 1;
            }
            let mut s = Vec::with_capacity(1024);
            game.format(&mut s).unwrap();
            {
                let mut writer = out.lock().unwrap();
                writer.write_all(s.as_ref()).unwrap();
            }
        }

        {
            let mut writer = out.lock().unwrap();
            writer.flush().unwrap();
        }

        self.wbdo_fails[0] = white_fails;
        self.wbdo_fails[1] = black_fails;
        self.wbdo_fails[2] = draw_fails;
        self.wbdo_fails[3] = okay;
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
pub fn pretty_print_fun<T>(list: &[T], f: impl Fn(&T) -> ()) {
    print!("[");
    for (i, l) in list.iter().enumerate() {
        f(l);
        if i != list.len() - 1 {
            print!(", ");
        }
    }
    println!("]");
}

// dunno if these are good or not, randomly generated primes
const HASH_PARAMS: [(u128, u128); 2] = [
    (3695980631838130373, 2951148049447309279),
    (8067664717278025697, 1835269452076389103),
];
pub struct BloomFilter {
    bitarr: Vec<AtomicU16>,
    k: usize,
}

impl BloomFilter {
    pub fn new(byte_count: usize) -> Self {
        // approx 4.5 bytes per position
        let n = byte_count as f64 / 4.5;
        // gives 0.01% false positive rate
        // since we get like 2-3% dupes I think this should be a decent target
        // should be every so slightly higher since I use the blocking filter,
        // but probably not a problem
        // actually let's just beef it up by 30% anyway
        let m = -n * 1.30 * f64::ln(0.01 / 100.) / f64::ln(2.).powi(2);
        let k = f64::ln(2.) * m / n;

        let size = (m + 16.) as usize / 16;
        let hashers = ((k + 1.) as usize).max(16);
        // hoped to cache line align all under hopes of doing everything in one block.
        // Too high fp
        let layout = Layout::from_size_align(size * size_of::<AtomicU16>(), 64).unwrap();
        let alooc = unsafe { alloc::alloc(layout) as *mut AtomicU16 };
        let mut vec = unsafe { Vec::from_raw_parts(alooc, size, size) };
        vec.iter_mut().for_each(|e| *e = AtomicU16::new(0));
        Self {
            bitarr: vec,
            k: hashers,
        }
    }

    pub fn probe_insert(&self, hashes: &[u64; 16], len: usize) -> u64 {
        let (a0, b0) = HASH_PARAMS[0];
        let (a1, b1) = HASH_PARAMS[1];
        let mut dupes = 0;
        for &hash in hashes.iter().take(len) {
            let hash = hash as u128;
            let h0 = (a0 * (hash + b0)) >> 64;
            let h1 = (a1 * (hash + b1)) >> 64;
            let h0 = h0 as usize;
            let h1 = h1 as usize;

            let idx = (h0 - h1) % self.bitarr.len();
            // let idx = idx & !63;
            prefetch_read(
                unsafe { self.bitarr.as_ptr().add(idx) },
                core::hint::Locality::L1,
            );
        }
        for &hash in hashes.iter().take(len) {
            let hash = hash as u128;
            let h0 = (a0 * (hash + b0)) >> 64;
            let h1 = (a1 * (hash + b1)) >> 64;
            let h0 = h0 as usize;
            let h1 = h1 as usize;

            let idx = (h0 - h1) % self.bitarr.len();
            // let idx = idx & !63;
            let mut found = true;

            for i in 1..=self.k {
                let rand = ((h0 + h1 * i) as u64) >> 60;
                let mask = 1 << rand;

                loop {
                    let min = (idx + i).min(self.bitarr.len() - 1);
                    let val = match self.bitarr[min].try_update(
                        Ordering::AcqRel,
                        Ordering::Acquire,
                        |curr| Some(curr | mask),
                    ) {
                        Err(_) => continue,
                        Ok(s) => s,
                    };

                    if val & mask == 0 {
                        found = false;
                    }
                    break;
                }
            }
            dupes += found as u64;
        }
        dupes
    }
}
