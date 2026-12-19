use core::{clone::Clone, iter::Iterator, mem::size_of};
use std::{collections::HashMap, random::random, sync::Arc, thread};

use crate::{
    arrayvec::ArrayVec,
    bitboard::Bitboard,
    board::{Board, Player},
    eval::eval,
    move_ordering::MultiList,
    movegen::MoveGen,
    moves::{DefaultMoveList, Move, MoveList},
    nnue::{CONST_NNUE, Column, NNUE},
    search::{PVTable, SDIDXOFFSET, SearchData, SearchNode, USE_NNUE},
    timestat::TimeStat,
    transtable::{TTEntry, TranspositionTable, perfttt::PerftTT},
    zobrist::{IdHash, Zobrist},
};

pub struct Engine {
    pub boards: Vec<Board>,
    pub moves: Vec<Move>,
    pub movegens: Vec<Option<MoveGen>>,
    pub ply_count: usize,
    pub statis: TimeStat,
    pub search: SearchData,
    pub tt: TranspositionTable,
    pub repeat: HashMap<Zobrist, u32, IdHash>,
    // I think this thing kind of big, so  that why stack overflow
    // guess make sense 2mb extra on stack in tests causes issues?
    pub pv_table: Box<PVTable>,

    // selfgen shit
    pub movescores: ArrayVec<(Move, i16), 256>,
    pub init_board: Board,
    pub suppress_print: bool,
    pub search_only: Option<Move>,

    pub nnue: &'static NNUE,
    accums: (Column, Column),
    pub use_nnue: bool,
}

impl Engine {
    pub fn new() -> Self {
        let nnue = &CONST_NNUE;
        let board = Board::default();
        let (stm, nstm) = NNUE::from_board(&board);
        let accums = nnue.compute_in(&stm, &nstm);
        let suppress_print = if cfg!(test) { true } else { false };
        let mut ret = Engine {
            boards: Vec::new(),
            moves: Vec::new(),
            movegens: Vec::new(),
            ply_count: 0,
            statis: TimeStat::new(),
            search: SearchData::new(),
            // tt size is default set in uci, as well as spinner setoption Hash
            tt: TranspositionTable::new(1 << 16),
            repeat: HashMap::with_hasher(IdHash::new()),

            pv_table: PVTable::new(1),

            movescores: ArrayVec::new(),
            init_board: Board::default(),
            suppress_print: suppress_print,
            search_only: None,
            nnue: nnue,
            accums: accums,
            use_nnue: USE_NNUE,
        };
        ret.set_board(Board::default());
        ret
    }

    pub fn clear(&mut self) {
        self.boards.clear();
        self.movegens.clear();
        self.moves.clear();
        self.ply_count = 0;
        self.repeat.clear();
    }

    pub fn set_board(&mut self, board: Board) {
        self.clear();
        self.repeat.insert(board.hash, 1);
        self.boards.push(board.clone());

        let (stm, nstm) = NNUE::from_board(&board);
        let accums = self.nnue.compute_in(&stm, &nstm);
        self.accums = accums;

        self.movegens.push(None);

        self.init_board = board;
        self.search.stack = vec![SearchNode::default(); 1 + SDIDXOFFSET];
    }

    pub fn make_move(&mut self, mov: Move) {
        let mut board = self.boards[self.ply_count].clone();

        self.moves.push(mov);
        // not sure if this is best approach tbh
        // fuck it if it works
        self.search.stack.push(SearchNode::new(&board, mov));
        if mov == Move::null() {
            board.make_null();
        } else {
            board.make_move(mov);
        }

        self.repeat
            .entry(board.hash)
            .and_modify(|e| *e += 1)
            .or_insert(1);

        if self.use_nnue {
            self.nnue.accum_update(
                &mut self.accums.0,
                &mut self.accums.1,
                &self.boards[self.boards.len() - 1],
                &board,
            );
        }
        self.movegens.push(None);
        self.ply_count += 1;
        self.statis.increment_nodes();

        self.boards.push(board);

        if self.repeat.len() > 1000 {
            panic!("game was searched more than 8192 deep!")
        }
    }

    pub fn undo_move(&mut self) {
        self.moves.pop();
        let board = self.boards.pop().unwrap();

        if self.use_nnue {
            self.nnue.accum_update(
                &mut self.accums.0,
                &mut self.accums.1,
                &board,
                &self.boards[self.boards.len() - 1],
            );
        }
        // let hash = unsafe { self.boards.pop().unwrap_unchecked().hash };
        let hash = board.hash;
        self.repeat.get_mut(&hash).map(|e| *e -= 1);
        if self.repeat.get(&hash).is_some_and(|e| *e == 0) {
            self.repeat.remove(&hash);
        }
        self.movegens.pop();
        self.ply_count -= 1;
        self.search.stack.pop();
    }

    pub fn ensure_movegen(&mut self) {
        match &self.movegens[self.ply_count] {
            None => {
                self.movegens[self.ply_count] = Some(MoveGen::new(&self.boards[self.ply_count]))
            }
            Some(_) => (),
        }
    }

    pub fn get_movegen(&self) -> Option<&MoveGen> {
        self.movegens.get(self.ply_count).unwrap().as_ref()
    }

    pub fn get_board(&self) -> &Board {
        self.boards.get(self.ply_count).unwrap()
    }

    pub fn add_wtime(&mut self, time: &str) -> Result<(), ()> {
        self.statis.add_wtime(time)
    }
    pub fn add_btime(&mut self, time: &str) -> Result<(), ()> {
        self.statis.add_btime(time)
    }
    pub fn add_winc(&mut self, time: &str) -> Result<(), ()> {
        self.statis.add_winc(time)
    }
    pub fn add_binc(&mut self, time: &str) -> Result<(), ()> {
        self.statis.add_binc(time)
    }
    pub fn add_movestogo(&mut self, moves: &str) -> Result<(), ()> {
        self.statis.add_movestogo(moves)
    }
    pub fn add_depth(&mut self, depth: &str) -> Result<(), ()> {
        self.statis.add_depth(depth)
    }
    pub fn add_movetime(&mut self, movetime: &str) -> Result<(), ()> {
        self.statis.add_movetime(movetime)
    }
    pub fn add_softnodes(&mut self, nodes: &str) -> Result<(), ()> {
        self.statis.add_softnodes(nodes)
    }
    pub fn add_hardnodes(&mut self, nodes: &str) -> Result<(), ()> {
        self.statis.add_hardnodes(nodes)
    }

    pub fn is_3rep(&self) -> bool {
        *self.repeat.get(&self.get_board().hash).unwrap_or(&0) >= 3
    }
    // maybe small gain not looking total 3 deep?
    // shouldn't be bugged this time :pray:
    // edit there was a bug, but not the one I expected so good enough
    pub fn is_2p_rep(&self) -> bool {
        *self.repeat.get(&self.get_board().hash).unwrap_or(&0) >= 2
    }

    /// size in mibibytes
    pub fn set_tt_size(&mut self, mut size: usize) {
        size <<= 20;
        let amount = size / size_of::<TTEntry>();
        self.tt = TranspositionTable::new(amount);
    }

    // from ucinewgame. Clears shit like tt and hh
    pub fn new_game(&mut self) {
        self.clear();
        self.tt.clear();
        self.search = SearchData::new();
    }

    pub fn make_random(&mut self) {
        let mov = self.get_random();
        if !mov.is_null() {
            self.make_move(mov);
        }
    }

    pub fn get_random(&mut self) -> Move {
        let mut list = DefaultMoveList::new();
        self.ensure_movegen();
        self.get_movegen()
            .unwrap()
            .generate_moves(self.get_board(), &mut list);
        use core::range::RangeInclusive;
        use std::random::random;

        if list.len() == 0 {
            return Move::null();
        }

        let range = RangeInclusive::from(0..=(list.len() - 1));
        let idx = random(range);
        list.get(idx)
    }

    pub fn push_ms(&mut self, mov: Move, score: i32) {
        assert!(i16::MIN as i32 <= score && i16::MAX as i32 >= score);
        self.movescores.push((mov, score as i16));
    }

    pub fn neval(&self) -> i32 {
        let (stm, nstm) = self.get_accums();
        if self.use_nnue {
            self.nnue.compute_out(stm, nstm)
        } else {
            self.nnue.eval(self.get_board())
        }
    }

    pub fn eval(&self) -> i32 {
        eval(self.get_movegen().unwrap(), self.get_board())
    }

    pub fn get_accums(&self) -> (&Column, &Column) {
        if self.get_board().player == Player::Black {
            (&self.accums.1, &self.accums.0)
        } else {
            (&self.accums.0, &self.accums.1)
        }
    }

    // -1 game not over
    // 0 black win
    // 1 draw
    // 2 white win
    // for use with the viriformat stuff
    pub fn game_outcome(&mut self) -> i32 {
        let mut list = DefaultMoveList::new();
        self.ensure_movegen();
        let mg = self.get_movegen().unwrap();
        mg.generate_moves(self.get_board(), &mut list);
        let board = self.get_board();

        // repetition draw
        if self.is_3rep() {
            return 1;
        }

        // 50 move rule
        if self.get_board().move50 == 100 {
            return 1;
        }

        // no legal moves
        if list.len() == 0 {
            if !mg.in_checkp() {
                return 1;
            }
            return match board.player {
                Player::Black => 2,
                Player::White => 0,
            };
        }

        // insufficient material
        let can_mate = |comb: Bitboard, king: Bitboard, knight: Bitboard, bishop: Bitboard| {
            if king | knight | bishop != comb {
                return true;
            }
            let kcount = knight.popcnt();
            let bcount = bishop.popcnt();
            // technically possible with 2 knights,
            // but only if opponent horrifically blunders
            // and we assume they don't
            if kcount <= 2 && bcount == 0 {
                return false;
            }
            if bcount == 1 && kcount == 0 {
                return false;
            }
            true
        };
        let white_mate = can_mate(
            board.white_combined,
            board.white[5],
            board.white[1],
            board.white[2],
        );
        let black_mate = can_mate(
            board.black_combined,
            board.black[5],
            board.black[1],
            board.black[2],
        );
        if !white_mate && !black_mate {
            return 1;
        }

        return -1;
    }

    pub fn set_multipv(&mut self, mpv: usize) {
        assert!(mpv <= 5);
        self.pv_table.multi_count = mpv;
    }

    pub fn pv_table(&self) -> &PVTable {
        &self.pv_table
    }

    pub fn topn_quiet(&mut self, n: usize) -> Option<Move> {
        let mut mp = MultiList::new(None);
        self.ensure_movegen();
        mp.generate_quiets(
            self.get_movegen().unwrap(),
            self.get_board(),
            &self.search,
            0,
        );
        let idx: usize = random(..);
        let idx = idx % (5 + mp.quiets.size().min(n - 2));
        let idx = idx.min(mp.quiets.size().min(n - 2));
        // eprintln!("?? idx {} size {}", idx, mp.quiets.size());
        let ret = mp.quiets().skip(1 + idx).next();
        // eprintln!("{}", ret.unwrap_or(Move::null()));
        ret
        // mp.quiets().skip(10).next()
    }

    pub fn set_search_only(&mut self, mov: Move) {
        self.search_only = Some(mov);
    }
    pub fn clear_search_only(&mut self) {
        self.search_only = None
    }

    pub fn init_perft<const DEBUG: bool, const BULK: bool>(
        tt: &Arc<PerftTT>,
        board: Board,
        depth: u32,
    ) -> (u64, u64) {
        let mut perfter = Perfter { tt: tt.clone() };
        perfter.perft::<true, DEBUG, BULK>(board, depth)
    }
}

pub struct Perfter {
    pub tt: Arc<PerftTT>,
}

impl Perfter {
    pub fn perft<const ROOT: bool, const DEBUG: bool, const BULK: bool>(
        &mut self,
        board: Board,
        depth: u32,
    ) -> (u64, u64) {
        if !BULK {
            if depth == 0 {
                return (1, 1);
            }
        }
        let board = board;
        let movegen = MoveGen::new(&board);

        if BULK {
            if depth > 1
                && let Some((tt_nodes, tt_depth)) = self.tt.get(board.hash)
                && tt_depth as u32 == depth
            {
                return (tt_nodes, 1 + tt_nodes);
            }

            if depth == 1 {
                if DEBUG {
                    let mut move_list = DefaultMoveList::new();
                    movegen.generate_moves(&board, &mut move_list);
                    for mov in move_list.iter() {
                        println!("{} - {}", mov, 1);
                    }
                }

                let len = movegen.count_moves(&board);
                return (len, 1 + len);
            }
        }

        let mut move_list = DefaultMoveList::new();
        movegen.generate_moves(&board, &mut move_list);
        let mut tot = (0, 1);
        let mut threads;
        threads = Vec::new();
        for &mov in move_list.iter() {
            let mut new_board = board.clone();
            if ROOT && BULK && depth > 4 {
                let mut perfter = Self {
                    tt: self.tt.clone(),
                };
                let thread = thread::spawn(move || {
                    new_board.make_move(mov);
                    let res = perfter.perft::<false, false, BULK>(new_board, depth - 1);

                    (mov, res)
                });
                threads.push(thread);
            } else {
                new_board.make_move(mov);
                let res = self.perft::<false, false, BULK>(new_board, depth - 1);
                tot.0 += res.0;
                tot.1 += res.1;
                if DEBUG {
                    println!("{} - {}", mov, res.0);
                }
            }
        }

        if ROOT && BULK {
            for thread in threads {
                let (mov, res) = thread.join().unwrap();
                tot.0 += res.0;
                tot.1 += res.1;
                if DEBUG {
                    println!("{} - {}", mov, res.0);
                }
            }
        }
        if depth > 1 {
            self.tt.try_set(tot.0, depth as u8, board.hash);
        }
        tot
    }
}
