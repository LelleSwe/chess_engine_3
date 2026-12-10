use core::{
    clone::Clone,
    fmt::{Display, Write},
    iter::Iterator,
};

use crate::{
    arrayvec::ArrayVec,
    bitboard::Bitboard,
    engine::Engine,
    eval::eval,
    move_ordering::{HHData, KillerData, MultiList},
    movegen::MoveGen,
    moves::{DefaultMoveList, Move, MoveList},
    transtable::{NodeType, TranspositionTable},
};

pub const USE_NNUE: bool = true;
pub const CHECKMATE: i32 = -32_000;

pub struct SearchData {
    pub hh: HHData,
    pub kl: KillerData,
    pub imp: [i32; 1024],
}

impl Engine {
    pub fn search(&mut self) -> Move {
        let mut movescores = ArrayVec::new();
        self.search.hh.decay();
        self.ensure_movegen();
        {
            let board = self.boards.get(self.ply_count).unwrap();
            self.statis.calc_deadlines(board.player);

            // weird stuff happening
            let mut wth = DefaultMoveList::new();
            self.get_movegen().unwrap().generate_moves(board, &mut wth);
            if wth.len() == 0 && !MoveGen::in_check(board) {
                return Move::null();
            };
        }

        let mut depth = self.statis.search_depth.unwrap_or(1) as i32;
        let mut best_move = Move::null();
        self.statis.should_search = true;
        'do_search: while !self.statis.soft_deadline_passed()
            && !self.statis.passed_depth(depth as i64)
        {
            // in some cases we can fully exhaust the search space, and need to break early
            if depth >= 1024 {
                break;
            }
            self.statis.set_depth(depth);
            let tt_entry = self.tt.get(self.get_board().hash);
            let score = if depth < 6
                || tt_entry.is_none()
                || tt_entry.is_some_and(|e| {
                    let (s, _) = e.get_scoretype();
                    Self::is_mating_score(s) || Self::gets_mated_score(s)
                }) {
                self.movescores.clear();
                match self.alpha_beta::<true, true>(CHECKMATE, -CHECKMATE, depth, 0) {
                    Ok(s) => s,
                    Err(()) => break 'do_search,
                }
            }
            // aspiration windows stuff
            else {
                // since depth > 1 we have done a search and tt entry must exist by
                // since we ban beta cutoffs at root (and initial search is with CHECKMATE alpha)
                // the node must be exact
                let (base, _) = tt_entry.unwrap().get_scoretype();
                let mut diff = 20;
                let mut lo = (base - diff).max(CHECKMATE);
                let mut hi = (base + diff).min(-CHECKMATE);
                loop {
                    self.movescores.clear();
                    let score = match self.alpha_beta::<true, true>(lo, hi, depth, 0) {
                        Ok(s) => s,
                        Err(()) => break 'do_search,
                    };

                    const IT: i32 = 512;
                    diff = (diff * 5) / 3;
                    if score < lo {
                        if diff < IT {
                            lo = (score - diff).max(CHECKMATE);
                        } else {
                            lo = CHECKMATE;
                        }
                        continue;
                    }
                    if score > hi {
                        if diff < IT {
                            hi = (score + diff).min(-CHECKMATE);
                        } else {
                            hi = -CHECKMATE;
                        }

                        continue;
                    }

                    break score;
                }
            };

            let curr_best_move = self.statis.best_move;

            if self.statis.should_search {
                // keep old until we finish search
                movescores.clear();
                self.movescores
                    .iter()
                    .for_each(|&elem| movescores.push(elem));
                depth += 1;
                best_move = curr_best_move;
                self.statis.set_best_score(score);
                if !self.suppress_print {
                    self.statis.print_status(self.tt.filled_size());
                }
            }

            // if we already found mate then no need to continue
            if Self::is_mating_score(score) {
                break;
            }
        }

        std::mem::swap(&mut movescores, &mut self.movescores);
        #[cfg(not(test))]
        self.statis.clear();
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
            if USE_NNUE {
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
            &self.search.hh,
            &self.search.kl,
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
            return Ok(alpha);
        }
        // this fucks with aspiration windows for some reason
        // maybe tt early return or smth?
        if !ROOT && PV {
            self.statis.pv_table.set_plies(plies);
        }
        // 3-fold repetition detection
        // if we are in root and 2+ rep, there is still legal moves available,
        // so we have to pick something. If it's 3rep the game is over anyway so who cares.
        // hoped 2+ rep would strenghten the engine a little since we can skip 4 plies at times,
        // but doesn't seem like it oh well. Prob too rare ig
        if (!ROOT && self.is_2p_rep()) || self.is_3rep() || self.get_board().move50 == 100 {
            return Ok(0);
        }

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
        let static_eval = if USE_NNUE {
            self.neval()
        } else {
            eval(self.get_movegen().unwrap(), self.get_board())
        };

        self.search.imp[plies] = static_eval;
        let improving = if plies >= 2 {
            static_eval - self.search.imp[plies - 2] > 0
        } else {
            false
        };

        let rfp_margin = 150 * (depth - improving as i32);
        // nmp didn't seem work, so let's try rfp instead
        // update that shit worked, +64 elo
        if !PV && !in_check && static_eval >= beta + rfp_margin {
            return Ok(static_eval);
        }

        // nmp
        let any_piece = {
            let mut ret = Bitboard(0);
            let board = self.get_board();

            ret |= board.get_all();
            ret &= !board.white_pawn & !board.black_pawn & !board.white_king & !board.black_king;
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
            &self.search.hh,
            &self.search.kl,
            plies,
        ) {
            // try some futility, see what happens
            if !PV
                && move_count > 1
                && !in_check
                && depth <= 5
                && !Self::is_mating_score(best_score)
                && !Self::gets_mated_score(best_score)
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
                && !Self::gets_mated_score(best_score)
                && !Self::is_mating_score(best_score)
                && move_count >= (4 + depth * depth) / (2 - improving as i32)
                && self.get_board().is_quiet(mov)
            {
                move_list.skip_quiets();
            }
            // pvs see
            // I think the move_count condition is unusual, but was measurable speedup
            // early moves are likely fine since I good-bad capture sort already anyway
            if depth < 6 && move_count > 3 {
                let w = -50 * depth;
                if !MoveGen::see_threshold(self.get_board(), move_list.wb_pin, mov, w) {
                    continue;
                }
            }

            move_count += 1;
            self.make_move(mov);
            let mut score = 0;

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
                    depth - 1 - reduction,
                    plies + 1,
                )?);
                if score > alpha {
                    score = Self::negate_score(self.alpha_beta::<false, false>(
                        -alpha - 1,
                        -alpha,
                        depth - 1,
                        plies + 1,
                    )?);
                }
            } else
            // null-window pvs
            if !PV || move_count > 1 {
                score = Self::negate_score(self.alpha_beta::<false, false>(
                    -alpha - 1,
                    -alpha,
                    depth - 1,
                    plies + 1,
                )?);
            }
            // full window pvs
            if PV && (move_count == 1 || score > alpha) {
                score = Self::negate_score(self.alpha_beta::<true, false>(
                    -beta,
                    -alpha,
                    depth - 1,
                    plies + 1,
                )?);
            }
            self.undo_move();

            // for selfgen random picking
            if ROOT {
                assert_eq!(score, score as i16 as i32);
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
                        self.statis.pv_table.push(mov, plies);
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
                    self.search.kl.write(mov, plies);
                    // ciekce in discord said depth^2 was ass so we're trying his idea instead
                    // okay linear was like +16 over quadratic we ball
                    let bonus = (300 * depth - 300).min(2500);
                    self.search.hh.update(mov, self.get_board().player, bonus);

                    for mov in move_list.quiets().take(move_list.qui_idx) {
                        self.search.hh.update(mov, self.get_board().player, -bonus);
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

        if ROOT {
            // dbg!(&self.statis.pv_table.len);
        }

        Ok(best_score)
    }

    pub fn gets_mated_score(score: i32) -> bool {
        score < CHECKMATE + 200
    }
    pub fn is_mating_score(score: i32) -> bool {
        score > -CHECKMATE - 200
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
pub struct PVTable {
    inner: [[Move; MAXPVSIZE]; MAXPVSIZE],
    len: [usize; MAXPVSIZE],
}

impl PVTable {
    pub fn new() -> Self {
        Self {
            inner: [[Move::null(); MAXPVSIZE]; MAXPVSIZE],
            len: [1; MAXPVSIZE],
        }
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

    pub fn set_plies(&mut self, plies: usize) {
        self.len[plies] = plies
    }
}

impl Display for PVTable {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let mut it = self.moves();
        let mut has_next = it.size_hint().0 > 1;
        while let Some(mov) = it.next() {
            std::fmt::Display::fmt(&mov, f)?;
            if has_next {
                f.write_char(' ')?;
            }
            has_next = it.size_hint().0 > 1;
        }
        Ok(())
    }
}
