use core::{
    clone::Clone,
    fmt::{Display, Write},
    iter::Iterator,
    ops::{Index, IndexMut},
};

use crate::{
    arrayvec::ArrayVec,
    bitboard::Bitboard,
    board::{Board, Piece, Player},
    engine::Engine,
    eval::eval,
    move_ordering::{HistoryData, KillerData, MultiList},
    movegen::MoveGen,
    moves::{DefaultMoveList, Move, MoveList},
    transtable::{NodeType, TranspositionTable},
};

pub const USE_NNUE: bool = true;
pub const CHECKMATE: i32 = -32_000;

pub const MAX_PLIES: usize = 1024;
pub struct SearchData {
    pub hh: Box<HistoryData>,
    pub stack: Vec<SearchNode>,
}

#[derive(Debug, Clone)]
pub struct SearchNode {
    pub mov: Move,
    pub piece: Piece,
    pub stm: Player,
    pub killer: KillerData,
    pub improve: i32,
    // int[to][pc], no?
    // wonder if adding one for null piece (for nmp)
    // is good idea. No clue! Let's try it
    // pub conthist: [[i32; 64]; 7],
    // wonder if this actually saves any compute. Slow stuff regardless
    pub conthistidx: usize,
}

impl Engine {
    pub fn search(&mut self) -> Move {
        self.statis.clear_stats();
        let mut movescores = ArrayVec::new();
        self.search.hh.decay();
        self.pv_table.clear();
        self.ensure_movegen();
        let max_lines = {
            let board = self.boards.get(self.ply_count).unwrap();
            self.statis.calc_deadlines(board.player);

            // weird stuff happening
            let mut wth = DefaultMoveList::new();
            self.get_movegen().unwrap().generate_moves(board, &mut wth);
            if wth.len() == 0 && !MoveGen::in_check(board) {
                return Move::null();
            };
            wth.len()
        };

        let mut move_score_raised = false;

        let mut depth = self.statis.search_depth.unwrap_or(1) as i32;
        let mut best_move = Move::null();
        let mut best_mate = -CHECKMATE;
        self.statis.should_search = true;
        'do_search: while !self.statis.soft_deadline_passed()
            && !self.statis.passed_depth(depth as i64)
        {
            self.statis.set_depth(depth);
            self.pv_table.clear();

            let mut inner_score = 0;
            let mut inner_move = Move::null();
            let mvlines = self.pv_table.multi_count.min(max_lines);
            for i in 0..mvlines {
                let (mut lo, mut hi, mut diff) = (CHECKMATE, -CHECKMATE, 0);
                if let Some(tt_entry) = self.tt.get(self.get_board().hash)
                    && depth >= 6
                    && !Self::is_anymate(tt_entry.get_scoretype().0)
                    // can't aspiration window in multipv,
                    // the best previous is unlikely to be matched by best next
                    && !self.pv_table.multi_startswith(tt_entry.best_move)
                {
                    // since depth > 1 we have done a search and tt entry must exist by
                    // since we ban beta cutoffs at root (and initial search is with CHECKMATE alpha)
                    // the node must be exact
                    let (base, _) = tt_entry.get_scoretype();
                    diff = 20;
                    lo = (base - diff).max(CHECKMATE);
                    hi = (base + diff).min(-CHECKMATE);
                }
                let score = loop {
                    self.movescores.clear();
                    let score = match self.alpha_beta::<true, true>(lo, hi, depth, 0) {
                        Ok(s) => s,
                        Err(()) => break 'do_search,
                    };
                    // aspiration windows stuff
                    if diff != 0 {
                        const IT: i32 = 512;
                        diff = (diff * 5) / 3;
                        if score <= lo {
                            if diff < IT {
                                lo = (score - diff).max(CHECKMATE);
                            } else {
                                lo = CHECKMATE;
                            }
                            continue;
                        }
                        if score >= hi {
                            if diff < IT {
                                hi = (score + diff).min(-CHECKMATE);
                            } else {
                                hi = -CHECKMATE;
                            }

                            continue;
                        }
                    }

                    break score;
                };

                if i == 0 {
                    inner_score = score;
                    inner_move = self.statis.best_move;
                }
                if self.statis.should_search {
                    self.pv_table.add_multi_line(score);
                }
            }

            if self.statis.should_search {
                // keep old until we finish search
                // if movescores.size() > 0 {
                //     assert!(self.movescores.size() > 0);
                // }
                if self.movescores.size() > 0 {
                    movescores.clear();
                    self.movescores
                        .iter()
                        .for_each(|&elem| movescores.push(elem));
                    if movescores.size() > 0 {
                        move_score_raised = true;
                    }
                }
                depth += 1;
                best_move = inner_move;
                self.statis.set_best_score(inner_score);
                if !self.suppress_print {
                    self.statis
                        .print_status(self.tt.filled_size(), &self.pv_table);
                }
            }

            // if we already found mate then no need to continue
            if Self::is_mating_score(inner_score) {
                if inner_score >= best_mate {
                    break;
                } else {
                    best_mate = inner_score;
                }
                // break;
            }

            // in some cases we can fully exhaust the search space, and need to break anyway
            if depth >= 1000 {
                break;
            }
        }

        std::mem::swap(&mut movescores, &mut self.movescores);
        if self.movescores.size() == 0 {
            eprintln!(
                "self {} tmp {} depth {} raised {}",
                self.movescores.size(),
                movescores.size(),
                depth,
                move_score_raised
            );
        }
        assert!(!self.movescores.iter().any(|e| e.0 == Move::null()));
        let mut scores = self.movescores.iter().map(|e| e.1).collect::<Vec<_>>();
        scores.sort_by_key(|e| -e);
        // pretty_print_list(&scores);
        // #[cfg(not(test))]
        best_move
    }

    pub fn quiescence_search(
        &mut self,
        mut alpha: i32,
        beta: i32,
        plies: usize,
    ) -> Result<i32, ()> {
        if self.is_2p_rep() || self.get_board().move50 == 100 {
            return Ok(0);
        }

        if !self.statis.should_search || self.statis.node_probe() {
            return Err(());
        }

        self.ensure_movegen();
        let in_check = self.get_movegen().unwrap().in_checkp();
        let mut best_score = if in_check {
            CHECKMATE
        } else {
            if self.use_nnue {
                self.neval()
            } else {
                eval(self.get_movegen().unwrap(), self.get_board())
            }
        };
        if best_score >= beta {
            return Ok(best_score);
        }
        if best_score > alpha {
            alpha = best_score;
        }
        if let Some(entry) = self.tt.get(self.get_board().hash) {
            let (unadj, node_type) = entry.get_scoretype();
            let mut forced = TranspositionTable::tt_to_score(unadj, plies as i32);
            // maybe this is the crash? Mate distance adjustment badness?
            if forced < CHECKMATE {
                forced = CHECKMATE;
            } else if forced > -CHECKMATE {
                forced = -CHECKMATE
            }
            if node_type == NodeType::Exact
                || (node_type == NodeType::Beta && forced >= beta)
                || (node_type == NodeType::Alpha && forced < alpha)
            {
                return Ok(forced);
            }
        }

        // saw a really interesting comment in sf discord. So unlike regular search
        // where tt move is generally best, in qsearch the tt move is generally bad.
        // Extrapolating from the brief messages, I think the idea is that
        // unlike in normal search where depth can prevent you from doing tt cutoffs,
        // in qs we don't care about that. So if a cut-node, we just cut like normal (with beta
        // bounds obv). Otherwise we get tt move and move on to loop. Since we didn't cut, then we
        // know the move isn't great, so there's generally no reason for us to consider it first if
        // e.g. mvv-lva could generate a good move to begin with
        let mut move_list = MultiList::new(None);
        if !in_check {
            move_list.skip_quiets();
        }
        move_list.skip_bad_capts();
        move_list.set_bad_see_cut(-100);
        // tt shit
        let mut best_move = Move::null();
        while let Some(mov) = move_list.next(
            self.get_board(),
            self.get_movegen().unwrap(),
            &self.search,
            plies,
        ) {
            self.make_move(mov);
            let score = Self::negate_score(self.quiescence_search(-beta, -alpha, plies + 1)?);
            self.undo_move();

            if score > best_score {
                best_score = score;
                if score > alpha {
                    best_move = mov;
                    alpha = score;
                    if score >= beta {
                        self.tt.set(
                            self.get_board().hash,
                            best_score,
                            -1,
                            best_move,
                            NodeType::Beta,
                            plies as i32,
                        );
                        return Ok(score);
                    }
                }
            }
        }

        self.tt.set(
            self.get_board().hash,
            best_score,
            -1,
            best_move,
            NodeType::Alpha,
            plies as i32,
        );

        Ok(best_score)
    }

    pub fn alpha_beta<const PV: bool, const ROOT: bool>(
        &mut self,
        mut alpha: i32,
        beta: i32,
        mut depth: i32,
        plies: usize,
    ) -> Result<i32, ()> {
        // unlikely to be the crash cause, but just in case ig
        if plies > 1000 {
            eprintln!("info string {}:{}", file!(), line!());
            return Ok(alpha);
        }
        if PV {
            self.pv_table.set_plies(plies);
        }
        // 3-fold repetition detection
        // if we are in root and 2+ rep, there is still legal moves available,
        // so we have to pick something. If it's 3rep the game is over anyway so who cares.
        // hoped 2+ rep would strenghten the engine a little since we can skip 4 plies at times,
        // but doesn't seem like it oh well. Prob too rare ig
        if (!ROOT && self.is_2p_rep()) || self.is_3rep() || self.get_board().move50 == 100 {
            return Ok(0);
        }

        if alpha >= beta {
            return Ok(alpha);
        }

        // self.search[plies + 1].killer.clear();
        let in_check = MoveGen::in_check(self.get_board());
        if in_check {
            depth += 1;
        }

        if !self.statis.should_search || self.statis.node_probe() {
            return Err(());
        }
        self.statis.max_seldepth(plies);

        self.ensure_movegen();
        if depth <= 0 {
            return self.quiescence_search(alpha, beta, plies);
            // return Ok(eval(self.get_movegen().unwrap(), self.get_board()));
        }

        let mut best_score = CHECKMATE;
        let mut tt_move = None;
        if let Some(entry) = self.tt.get(self.get_board().hash) {
            let (unadj, node_type) = entry.get_scoretype();
            let forced = TranspositionTable::tt_to_score(unadj, plies as i32);
            if entry.depth >= depth as i16 {
                if !PV {
                    if node_type == NodeType::Exact
                        || (node_type == NodeType::Beta && forced >= beta)
                        || (node_type == NodeType::Alpha && forced < alpha)
                    {
                        return Ok(forced);
                    }
                }
            }
            // seemingly loses elo?
            // not really sure why it's spitting null moves, but whatever
            // +18 elo to not put tt in depth check
            // okay so if no move raises alpha in search,
            // then no best move to store in tt, hence null move. Explains a lot
            if !entry.best_move.is_null() {
                tt_move = Some(entry.best_move);
            }
        }
        // iir
        if !ROOT && !in_check && tt_move.is_none() && depth > 3 {
            depth -= 1;
        }

        // let static_eval = eval(self.get_movegen().unwrap(), self.get_board());
        let static_eval = if self.use_nnue {
            self.neval()
        } else {
            eval(self.get_movegen().unwrap(), self.get_board())
        };
        let stat_tt_adj = self
            .tt
            .get(self.get_board().hash)
            .map(|e| e.get_scoretype().0)
            .filter(|&e| !Self::is_anymate(e))
            .unwrap_or(static_eval);

        self.search[plies].improve = static_eval;
        let improving = if plies >= 2 {
            static_eval - self.search[plies - 2].improve > 0
        } else {
            false
        };

        let rfp_margin = 150 * (depth - improving as i32);
        // nmp didn't seem work, so let's try rfp instead
        // update that shit worked, +64 elo
        if !PV && !in_check && stat_tt_adj >= beta + rfp_margin {
            return Ok(stat_tt_adj);
        }

        // nmp
        let any_piece = {
            let mut ret = Bitboard(0);
            let board = self.get_board();

            ret |= board.get_all();
            ret &= !board.white[0] & !board.black[0] & !board.white[5] & !board.black[5];
            ret
        };
        if !PV
            && !in_check
            && depth > 3
            && any_piece.popcnt() >= 1
            && static_eval >= beta
            && !Self::is_mating_score(beta)
        {
            let r = 2 + depth / 4;
            let depth = (depth - 1 - r).max(0);
            self.make_move(Move::null());
            let score = Self::negate_score(self.alpha_beta::<false, false>(
                -beta,
                -(beta - 1),
                depth,
                plies + 1,
            )?);
            self.undo_move();
            if score >= beta {
                return Ok(if Self::is_mating_score(score) {
                    beta
                } else {
                    score
                });
            }
        }

        let mut best_move = Move::null();
        let mut move_list = MultiList::new(tt_move);
        let mut move_count: i32 = 0;
        let mut alpha_raised = false;
        while let Some(mov) = move_list.next(
            self.get_board(),
            self.get_movegen().unwrap(),
            &self.search,
            plies,
        ) {
            // multipv
            if ROOT && self.pv_table.multi_startswith(mov) {
                continue;
            }
            // so we can intentionally blunder in datagen
            // thanks shah
            if ROOT && self.search_only.is_some_and(|e| mov != e) {
                continue;
            }
            // try some futility, see what happens
            if !PV
                && move_count > 1
                && !in_check
                && depth <= 5
                && !Self::is_anymate(best_score)
                && self.get_board().is_quiet(mov)
            {
                let fp_margin = 300 + 150 * depth;
                if best_score + fp_margin <= alpha {
                    move_list.skip_quiets();
                }
            }
            // lmp
            if !ROOT
                && !in_check
                && !Self::is_anymate(best_score)
                && move_count >= (4 + depth * depth) / (2 - improving as i32)
                && self.get_board().is_quiet(mov)
            {
                move_list.skip_quiets();
            }
            // pvs see
            // I think the move_count condition is unusual, but was measurable speedup
            // early moves are likely fine since I good-bad capture sort already anyway
            if !ROOT && depth < 6 && move_count > 3 {
                let w = -50 * depth;
                if !MoveGen::see_threshold(self.get_board(), move_list.wb_pin, mov, w) {
                    continue;
                }
            }

            move_count += 1;
            self.make_move(mov);
            let mut score = 0;

            let s_depth = depth - 1;
            // lmr
            // I should change these conditions shouldn't I
            if depth >= 3 && move_count > 4 {
                // let's try this, see what happens
                let base = (512 + depth.ilog2() as i32 * move_count.ilog2() as i32 * 384) / 1024;
                let reduction =
                    (base - in_check as i32 - PV as i32 - move_list.is_capture() as i32).max(0);
                score = Self::negate_score(self.alpha_beta::<false, false>(
                    -alpha - 1,
                    -alpha,
                    s_depth - reduction,
                    plies + 1,
                )?);
                if score > alpha {
                    score = Self::negate_score(self.alpha_beta::<false, false>(
                        -alpha - 1,
                        -alpha,
                        s_depth,
                        plies + 1,
                    )?);
                }
            } else
            // null-window pvs
            if !PV || move_count > 1 {
                score = Self::negate_score(self.alpha_beta::<false, false>(
                    -alpha - 1,
                    -alpha,
                    s_depth,
                    plies + 1,
                )?);
            }
            // full window pvs
            if PV && (move_count == 1 || score > alpha) {
                score = Self::negate_score(self.alpha_beta::<true, false>(
                    -beta,
                    -alpha,
                    s_depth,
                    plies + 1,
                )?);
            }
            self.undo_move();

            // for selfgen random picking
            if ROOT {
                assert_eq!(score, score as i16 as i32);
                assert_ne!(Move::null(), mov);
                self.movescores.push((mov, score as i16));
            }

            // spicy idea found in davber engine. If root, then first move is tt. tt will
            // likely be real PV, so it failing low will very likely be bc
            // aspiration windows were too strict
            // if not then f us now we do full window search instead :P
            if ROOT && move_count == 1 && score < alpha {
                return Ok(score);
            }
            if score > best_score {
                best_score = score;
                if score > alpha {
                    alpha_raised = true;
                    alpha = score;
                    best_move = mov;
                    if ROOT {
                        self.statis.best_move = best_move;
                    }
                    if PV {
                        self.pv_table.push(mov, plies);
                    }
                }
            }
            if score >= beta {
                self.tt.set(
                    self.get_board().hash,
                    best_score,
                    depth as i16,
                    best_move,
                    NodeType::Beta,
                    plies as i32,
                );
                // realized that going by stages is flawed, tt move can be quiet and then check fails
                // so we check per move now too
                // okay nevermind 0 elo diff whatever
                if move_list.is_quiet() || self.get_board().is_quiet(mov) {
                    self.search[plies].killer.write(mov);
                    // ciekce in ep discord said depth^2 was ass so we're trying his idea instead
                    // okay linear was like +16 over quadratic we ball
                    let main_bonus = (300 * depth - 300).min(2500);
                    self.search
                        .hh
                        .update_main(mov, self.get_board().player, main_bonus);

                    // conthist
                    let cont_bonus = (250 * depth - 100).min(2500);
                    let stm = bool::from(self.get_board().player) as usize;
                    if plies >= 1
                        // && self.search[plies - 2].piece != Piece::NoPiece
                        && self.search[plies - 1].piece != Piece::NoPiece
                        && self.search[plies].piece != Piece::NoPiece
                    {
                        let pc = self.get_board().get_piece(Bitboard::from(mov.from_sq())) as usize;
                        let base =
                            &mut self.search.cont_get_mut(plies - 1)[stm][pc][mov.to_sq() as usize];
                        *base = HistoryData::clamp(*base as i16, cont_bonus as i16) as i32;
                        // let base =
                        //     &mut self.search.cont_get_mut(plies - 2)[stm][pc][mov.to_sq() as usize];
                        // *base = HistoryData::clamp(*base as i16, cont_bonus as i16) as i32;
                    }

                    // penalise old moves
                    for mov in move_list.quiets().take(move_list.qui_idx) {
                        let pc = self.get_board().get_piece(Bitboard::from(mov.from_sq())) as usize;
                        self.search
                            .hh
                            .update_main(mov, self.get_board().player, -main_bonus);
                        if plies >= 1
                            // && self.search[plies - 2].piece != Piece::NoPiece
                            && self.search[plies - 1].piece != Piece::NoPiece
                            && self.search[plies].piece != Piece::NoPiece
                        {
                            let base = &mut self.search.cont_get_mut(plies - 1)[stm][pc]
                                [mov.to_sq() as usize];
                            *base = HistoryData::clamp(*base as i16, -cont_bonus as i16) as i32;
                            // let base = &mut self.search.cont_get_mut(plies - 2)[stm][pc]
                            //     [mov.to_sq() as usize];
                            // *base = HistoryData::clamp(*base as i16, -cont_bonus as i16) as i32;
                        }
                    }
                }
                if !ROOT {
                    return Ok(score);
                }
            }
        }

        if best_score == CHECKMATE && !in_check {
            best_score = 0
        }

        let nodetype = if alpha_raised {
            NodeType::Exact
        } else {
            NodeType::Alpha
        };
        self.tt.set(
            self.get_board().hash,
            best_score,
            depth as i16,
            best_move,
            nodetype,
            plies as i32,
        );

        Ok(best_score)
    }

    pub fn gets_mated_score(score: i32) -> bool {
        score < CHECKMATE + 200
    }
    pub fn is_mating_score(score: i32) -> bool {
        score > -CHECKMATE - 200
    }
    pub fn is_anymate(score: i32) -> bool {
        Self::gets_mated_score(score) || Self::is_mating_score(score)
    }

    pub fn negate_score(mut score: i32) -> i32 {
        // delay opponent mates as long as possible
        if Self::gets_mated_score(score) {
            score += 1;
        }
        -score
    }
}

const MAXPVSIZE: usize = 1024;
pub const MAX_PVS: usize = 5;
pub struct PVTable {
    inner: [[Move; MAXPVSIZE]; MAXPVSIZE],
    len: [usize; MAXPVSIZE],
    pub multi_count: usize,
    multi_pv: [[Move; MAXPVSIZE]; MAX_PVS],
    pub multi_len: [usize; MAX_PVS],
    multi_scores: [i32; MAX_PVS],
    pub multi_filled: usize,
}

impl PVTable {
    // never inline otherwise lto=fat collides with other and pre-box stack overflows
    #[inline(never)]
    pub fn new(multi_pv: usize) -> Box<Self> {
        Box::new(Self {
            inner: [[Move::null(); MAXPVSIZE]; MAXPVSIZE],
            len: [1; MAXPVSIZE],
            multi_count: multi_pv,
            multi_pv: [[Move::null(); MAXPVSIZE]; MAX_PVS],
            multi_len: [0; MAX_PVS],
            multi_scores: [0; MAX_PVS],
            multi_filled: 0,
        })
    }

    pub fn push(&mut self, mov: Move, plies: usize) {
        for i in plies..self.len[plies + 1] {
            self.inner[plies][i] = self.inner[plies + 1][i];
        }
        self.inner[plies][plies] = mov;
        self.len[plies] = self.len[plies + 1]
    }

    pub fn moves(&self) -> impl Iterator<Item = Move> {
        self.inner[0].iter().take(self.len[0]).map(|e| e.clone())
    }

    pub fn multi_moves(&self, idx: usize) -> impl Iterator<Item = Move> {
        self.multi_pv[idx]
            .iter()
            .take(self.multi_len[idx])
            .map(|e| e.clone())
    }

    pub fn set_plies(&mut self, plies: usize) {
        self.len[plies] = plies
    }

    pub fn clear(&mut self) {
        self.len.iter_mut().for_each(|e| *e = 0);
        self.multi_filled = 0;
        self.multi_len.iter_mut().for_each(|e| *e = 0);
        self.multi_pv.iter_mut().for_each(|e| e[0] = Move::null());
    }

    pub fn add_multi_line(&mut self, score: i32) {
        let mut i = 0;
        while i < self.len[0]
            && let mov = self.inner[0][i]
        {
            self.multi_pv[self.multi_filled][i] = mov;
            i += 1;
        }
        self.multi_len[self.multi_filled] = self.len[0];
        self.multi_scores[self.multi_filled] = score;
        self.multi_filled += 1;
    }

    pub fn sort_multi(&mut self) {
        let mut idxscore = [(0, 0); MAX_PVS];
        for (i, &score) in self.multi_scores.iter().enumerate().take(self.multi_filled) {
            idxscore[i] = (i, score);
        }
        idxscore[..self.multi_filled].sort_unstable_by_key(|e| -e.1);
        for i in 0..self.multi_filled {
            for j in 1..self.multi_filled {
                if idxscore[j].0 == i {
                    idxscore.swap(i, j);
                    for k in 0..self.multi_len[i].max(self.multi_len[j]) as usize {
                        let a = self.multi_pv[i][k];
                        let b = self.multi_pv[j][k];

                        self.multi_pv[i][k] = b;
                        self.multi_pv[j][k] = a;
                    }
                    self.multi_len.swap(i, j);
                    self.multi_scores.swap(i, j);
                }
            }
        }
    }

    pub fn get_multi_lines(&self) -> Vec<(&[Move], i32)> {
        self.multi_pv
            .iter()
            .enumerate()
            .map(|(i, e)| &e[..self.multi_len[i]])
            .zip(self.multi_scores.iter().map(|e| *e))
            .take(self.multi_filled)
            .collect()
    }

    pub fn multi_startswith(&self, mov: Move) -> bool {
        self.multi_pv
            .iter()
            .map(|e| e[0])
            .take(self.multi_filled)
            .any(|e| e == mov)
    }
}

impl Display for PVTable {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        for i in 0..self.multi_filled {
            let mut it = self.multi_moves(i);
            let mut has_next = it.size_hint().0 > 1;
            if self.multi_filled > 1 {
                f.write_str("multipv ")?;
                Display::fmt(&(i + 1), f)?;
                f.write_char(' ')?;
            } else {
                f.write_str("pv ")?;
            }
            while let Some(mov) = it.next() {
                std::fmt::Display::fmt(&mov, f)?;
                if has_next {
                    f.write_char(' ')?;
                }
                has_next = it.size_hint().0 > 1;
            }
            if i != self.multi_filled - 1 {
                f.write_char(' ')?;
            }
        }
        Ok(())
    }
}

impl Default for SearchNode {
    fn default() -> Self {
        Self {
            stm: Player::White,
            mov: Move::null(),
            piece: Piece::NoPiece,
            killer: KillerData::new(),
            improve: 0,
            conthistidx: 0, // conthist: [[0; 64]; 7],
        }
    }
}

impl SearchNode {
    pub fn new(board: &Board, mov: Move) -> Self {
        let stm = bool::from(board.player) as usize;
        let to = mov.to_sq() as usize;
        // what do on null move?
        let piece = if mov.is_null() {
            Piece::NoPiece
        } else {
            board.get_piece(Bitboard::from(mov.from_sq()))
        };
        let pc = piece as usize;

        Self {
            stm: board.player,
            mov: mov,
            piece: piece,
            killer: KillerData::new(),
            improve: 0,
            conthistidx: (stm * 7 * 64) + (pc * 64) + to,
        }
    }
}

impl SearchData {
    // never inline otherwise lto=fat collides with other and pre-box stack overflows
    #[inline(never)]
    pub fn new() -> Self {
        Self {
            hh: Box::new(HistoryData::new()),
            stack: vec![SearchNode::default(); SDIDXOFFSET + 1],
        }
    }

    pub fn cont_get(&self, plies: usize) -> &[[[i32; 64]; 7]; 2] {
        let entry = &self[plies];
        &self.hh.conthist[entry.conthistidx]
    }
    pub fn cont_get_mut(&mut self, plies: usize) -> &mut [[[i32; 64]; 7]; 2] {
        let entry = &self[plies];
        &mut self.hh.conthist[entry.conthistidx]
    }
}

pub const SDIDXOFFSET: usize = 1;
// observe:
// hacky stuff!
impl Index<usize> for SearchData {
    type Output = SearchNode;
    fn index(&self, index: usize) -> &Self::Output {
        &self.stack[index + SDIDXOFFSET]
    }
}
impl IndexMut<usize> for SearchData {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.stack[index + SDIDXOFFSET]
    }
}
