use std::process::exit;

use crate::{
    engine::Engine,
    eval::eval,
    movegen::{DefaultMoveGen, MoveGen},
    moves::Move,
    mvvlvabfhh::{BFHHData, BFHHMoveList, MVVLVAMoveList},
    transtable::NodeType,
};

pub const CHECKMATE: i32 = -100_000;
const MOVESCORES: bool = false;
const MOVESCORES2: bool = false;

pub struct SearchData {
    pub hhbf: BFHHData,
}

impl<MG: MoveGen> Engine<MG> {
    pub fn search(&mut self) -> Move {
        self.ensure_movegen();
        {
            let board = self.boards.get(self.ply_count).unwrap();
            self.statis.calc_deadlines(board.player);
        }
        let mut evals = Vec::new();

        let mut depth = self.statis.search_depth.unwrap_or(1) as i32;
        let mut best_move = Move::null();
        self.statis.should_search = true;
        while !self.statis.soft_deadline_passed() && !self.statis.passed_depth(depth as i64) {
            // eprintln!("depth to search?? {}", depth);
            evals.clear();
            let mut best_score = CHECKMATE;
            let mut curr_best_move = Move::null();
            self.statis.set_depth(depth);
            let move_list = MVVLVAMoveList::new(self.get_board(), self.get_movegen().unwrap());
            for mov in move_list.iter() {
                self.make_move(*mov);
                eprintln!("{} - {}", mov, self.is_3rep());
                let score = Self::negate_score(self.alpha_beta(CHECKMATE, -best_score, depth - 1));
                self.undo_move();
                evals.push((*mov, score));
                if MOVESCORES {
                    eprintln!(
                        "move: {}, score: {}, best before: {}",
                        mov, score, best_score
                    );
                }

                if self.statis.should_search && score > best_score {
                    // alpha = best_score;
                    best_score = score;
                    curr_best_move = *mov;
                }
            }
            let move_list = BFHHMoveList::new(
                self.get_board(),
                self.get_movegen().unwrap(),
                &self.search.hhbf,
            );
            for mov in move_list.iter() {
                self.make_move(mov);
                eprintln!("{} - {}", mov, self.is_3rep());
                let score = Self::negate_score(self.alpha_beta(CHECKMATE, -best_score, depth - 1));
                self.undo_move();
                evals.push((mov, score));
                if MOVESCORES {
                    eprintln!(
                        "move: {}, score: {}, best before: {}",
                        mov, score, best_score
                    );
                }

                if self.statis.should_search && score > best_score {
                    // alpha = best_score;
                    best_score = score;
                    curr_best_move = mov;
                }
            }

            if self.statis.should_search {
                depth += 1;
                best_move = curr_best_move;
                self.statis.set_best_score(best_score);
                self.statis.print_status();
                println!(
                    "info string [{}:{}] {} {}",
                    file!(),
                    line!(),
                    best_score,
                    best_move
                );
                if self.statis.total_nodes == 0 {
                    exit(1);
                    eprintln!("{}", self.get_board());
                    // dbg!(&self.repeat);
                    dbg!(self.get_board());
                    for mov in &self.moves {
                        eprint!("{} ", mov);
                    }
                    eprintln!("");
                    for i in &self.repeat {
                        eprint!("({}, {}) ", i.0.0, i.1);
                    }
                    eprintln!("");
                    eprintln!("{}", &self.boards[0]);
                    // for _ in 0..31_000 {
                    //     println!("info string www");
                    // }
                    exit(1)
                }
            }

            // if we already found mate then no need to continue
            if Self::is_mating_score(best_score) {
                break;
            }
        }

        if MOVESCORES2 {
            for (a, b) in evals {
                eprintln!("{} - {}", a, b);
            }
        }

        self.statis.clear();
        best_move
    }

    pub fn quiescence_search(&mut self, mut alpha: i32, beta: i32) -> i32 {
        if !self.statis.should_search || self.statis.node_probe() {
            return alpha;
        }
        self.statis.increment_nodes();

        // let mut best_score = CHECKMATE;
        self.ensure_movegen();
        let mut best_score = eval(self.get_movegen().unwrap(), self.get_board());
        if best_score >= beta {
            return best_score;
        }
        if best_score > alpha {
            alpha = best_score;
        }

        let move_list = MVVLVAMoveList::new(self.get_board(), self.get_movegen().unwrap());
        for mov in move_list.iter() {
            self.make_move(*mov);
            let score = Self::negate_score(self.quiescence_search(-beta, -alpha));
            self.undo_move();

            if !self.statis.should_search {
                return best_score;
            }
            if score > best_score {
                best_score = score;
                if score > alpha {
                    alpha = score;
                    if score > beta {
                        return score;
                    }
                }
            }
        }

        // eval(self.get_movegen().unwrap(), self.get_board())
        best_score
    }

    pub fn alpha_beta(&mut self, mut alpha: i32, beta: i32, mut depth: i32) -> i32 {
        // 3-fold repetition detection
        if self.is_3rep() {
            return 0;
        }

        let in_check = DefaultMoveGen::in_check(self.get_board());
        if in_check {
            depth += 1;
        }

        if !self.statis.should_search || self.statis.node_probe() {
            return alpha;
        }
        self.statis.increment_nodes();

        self.ensure_movegen();
        if depth == 0 {
            return self.quiescence_search(alpha, beta);
            // return eval(self.get_movegen().unwrap(), self.get_board());
        }

        let mut best_move = Move::null();
        let mut best_score = CHECKMATE;
        if let Some(entry) = self.tt.get(self.get_board().hash) {
            let forced = entry.score;
            if entry.depth >= depth as i16 {
                if entry.node_type == NodeType::Exact
                    || (entry.node_type == NodeType::Beta && forced >= beta)
                    || (entry.node_type == NodeType::Alpha && forced < alpha)
                {
                    return entry.score;
                }

                // seemingly loses elo?
                best_move = entry.best_move;
                debug_assert_ne!(best_move, Move::null());
                self.make_move(best_move);
                let score = Self::negate_score(self.alpha_beta(-beta, -alpha, depth - 1));
                self.undo_move();
                if score > best_score {
                    best_score = score;
                    if score > alpha {
                        alpha = score;
                        if score > beta {
                            if !self.statis.should_search {
                                self.tt.set(
                                    self.get_board().hash,
                                    best_score,
                                    depth as i16,
                                    best_move,
                                    NodeType::Beta,
                                );
                            }

                            return score;
                        }
                    }
                }
            }
        }

        let move_list = MVVLVAMoveList::new(self.get_board(), self.get_movegen().unwrap());
        for mov in move_list.iter() {
            if *mov == best_move {
                continue;
            }
            self.make_move(*mov);
            let score = Self::negate_score(self.alpha_beta(-beta, -alpha, depth - 1));
            self.undo_move();

            if !self.statis.should_search {
                return best_score;
            }
            if score > best_score {
                best_score = score;
                best_move = *mov;
                if score > alpha {
                    alpha = score;
                    if score > beta {
                        if !self.statis.should_search {
                            self.tt.set(
                                self.get_board().hash,
                                best_score,
                                depth as i16,
                                best_move,
                                NodeType::Beta,
                            );
                        }
                        return score;
                    }
                }
            }
        }

        let move_list = BFHHMoveList::new(
            self.get_board(),
            self.get_movegen().unwrap(),
            &self.search.hhbf,
        );
        for mov in move_list.iter() {
            if mov == best_move {
                continue;
            }
            self.make_move(mov);
            let score = Self::negate_score(self.alpha_beta(-beta, -alpha, depth - 1));
            self.undo_move();

            if !self.statis.should_search {
                return best_score;
            }
            if score > best_score {
                best_score = score;
                best_move = mov;
                if score > alpha {
                    alpha = score;
                    if score > beta {
                        if !self.statis.should_search {
                            self.tt.set(
                                self.get_board().hash,
                                best_score,
                                depth as i16,
                                best_move,
                                NodeType::Beta,
                            );
                        }
                        self.search.hhbf.incr_hh(mov, self.get_board().player);
                        return score;
                    }
                } else {
                    self.search.hhbf.incr_bf(mov, self.get_board().player);
                }
            } else {
                self.search.hhbf.incr_bf(mov, self.get_board().player);
            }
        }

        if best_score == CHECKMATE && !in_check {
            best_score = 0
        }

        self.tt.set(
            self.get_board().hash,
            best_score,
            depth as i16,
            best_move,
            NodeType::Exact,
        );

        best_score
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
