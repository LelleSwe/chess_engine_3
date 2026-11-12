use crate::{
    engine::Engine,
    eval::eval,
    movegen::{DefaultMoveGen, MoveGen},
    moves::{DefaultMoveList, Move, MoveList},
    transtable::NodeType,
};

pub const CHECKMATE: i32 = -100_000;
const MOVESCORES: bool = false;

pub struct SearchData;

impl<MG: MoveGen> Engine<MG> {
    pub fn search(&mut self) -> Move {
        self.ensure_movegen();
        let movegen = self.movegens.get(self.ply_count).unwrap().as_ref().unwrap();
        let board = self.boards.get(self.ply_count).unwrap();
        self.statis.calc_deadlines(board.player);

        let mut move_list = DefaultMoveList::new();
        movegen.generate_moves(board, &mut move_list);

        let mut depth = self.statis.search_depth.unwrap_or(1) as i32;
        let mut best_move = Move::null();
        while !self.statis.soft_deadline_passed() && !self.statis.passed_depth(depth as i64) {
            // eprintln!("depth to search?? {}", depth);
            let mut best_score = CHECKMATE;
            self.statis.set_depth(depth);
            self.statis.set_best_score(0);
            if MOVESCORES {
                eprintln!("[{}:{}] {}", file!(), line!(), &move_list);
            }
            for mov in move_list.iter() {
                self.make_move(*mov);
                let score = Self::negate_score(self.alpha_beta(CHECKMATE, -best_score, depth - 1));
                self.undo_move();
                if MOVESCORES {
                    eprintln!(
                        "move: {}, score: {}, best before: {}",
                        mov, score, best_score
                    );
                }

                if score > best_score {
                    // alpha = best_score;
                    best_score = score;
                    self.statis.set_best_score(score);
                    best_move = *mov;
                }
            }

            depth += 1;
            self.statis.print_status();

            // if we already found mate then no need to continue
            // if Self::is_mating_score(best_score) {
            //     break;
            // }
        }

        self.statis.clear();
        best_move
    }

    pub fn alpha_beta(&mut self, mut alpha: i32, beta: i32, mut depth: i32) -> i32 {
        // if self.get_board().hash.0 == 119381162042664387486575476619514324347 {
        //     eprintln!("brooooo\n{}", self.get_board());
        // }
        if self.get_board().hash.0 == 55037136652283196825729032456447787952 {
            eprintln!("brooooo2\n{}", self.get_board());
            eprintln!("{}", self.get_board().enp_square);
        }

        // 3-fold repetition detection
        if self.repeat.contains(&self.get_board().hash) {
            return 0;
        }
        self.repeat.insert(self.get_board().hash);

        // let in_check = match catch_unwind(AssertUnwindSafe(|| {
        //     DefaultMoveGen::in_check(self.get_board())
        // })) {
        //     Ok(s) => s,
        //     Err(_) => {
        //         for b in &self.boards {
        //             // dbg!(b);
        //             eprintln!("{}", b);
        //         }
        //         panic!()
        //     }
        // };
        let in_check = DefaultMoveGen::in_check(self.get_board());
        if in_check {
            depth += 1;
        }

        if self.statis.node_probe() {
            return alpha;
        }
        self.statis.increment_nodes();

        self.ensure_movegen();
        if depth == 0 {
            return eval(self.get_movegen().unwrap(), self.get_board());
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

                // eprintln!(
                //     "{}, {}, {}, {}",
                //     entry.hash.0, entry.score, entry.depth, entry.best_move
                // );

                // seemingly loses elo?
                best_move = entry.best_move;
                debug_assert_ne!(best_move, Move::null());
                if self.get_board().hash.0 == 55037136652283196825729032456447787952 {
                    eprintln!("brooooo4\n{}", self.get_board());
                    eprintln!("best move {}", best_move);
                    self.make_move(best_move);
                    eprintln!("brooooo\n{}", self.get_board());
                    panic!();
                }
                self.make_move(best_move);
                let score = Self::negate_score(self.alpha_beta(-beta, -alpha, depth - 1));
                self.undo_move();
                if score > best_score {
                    best_score = score;
                    if score > alpha {
                        alpha = score;
                        if score > beta {
                            self.tt.set(
                                self.get_board().hash,
                                best_score,
                                depth as i16,
                                best_move,
                                NodeType::Beta,
                            );
                            return score;
                        }
                    }
                }
            }
        }

        let mut move_list = DefaultMoveList::new();
        {
            let movegen = self.get_movegen().unwrap();
            let board = self.get_board();
            movegen.generate_moves(board, &mut move_list);
        }

        '_wth: {
            let mut legal = false;
            if best_move == Move::null() {
                legal = true;
            }
            for mov in move_list.iter() {
                if *mov == best_move {
                    legal = true;
                }
            }
            if !(legal) {
                eprintln!("uh oh stinky, {}", best_move);
                eprintln!("{}", move_list);
                eprintln!("{}", &self.get_board());
                let hash = self.get_board().hash;
                eprintln!(
                    "zobrists? {} {}",
                    hash.0,
                    self.tt.get(hash).map(|f| f.hash.0).unwrap_or(0)
                );
                panic!();
            }
        }

        if self.get_board().hash.0 == 55037136652283196825729032456447787952 {
            eprintln!("brooooo6\n{}", move_list);
        }
        for mov in move_list.iter() {
            if *mov == Move::null() {
                eprintln!("null move in move list??");
            }
            if *mov == best_move {
                continue;
            }
            self.make_move(*mov);
            let score = Self::negate_score(self.alpha_beta(-beta, -alpha, depth - 1));
            self.undo_move();
            // eprintln!(
            //     "trying move {}, score {}, alpha {}, beta {}, depth {}",
            //     mov, score, alpha, beta, depth
            // );

            if score > best_score {
                best_score = score;
                best_move = *mov;
                if score > alpha {
                    alpha = score;
                    if score > beta {
                        if self.get_board().hash.0 == 55037136652283196825729032456447787952 {
                            eprintln!("brooooo5\n{}", self.get_board());
                            eprintln!("best move {}", best_move);
                        }
                        self.tt.set(
                            self.get_board().hash,
                            best_score,
                            depth as i16,
                            best_move,
                            NodeType::Beta,
                        );
                        return score;
                    }
                }
            }
        }

        if best_score == CHECKMATE && !in_check {
            if move_list.len() != 0 {
                eprintln!("[{}:{}] {}", file!(), line!(), &move_list);
                panic!(
                    "we somehow got legal moves and are not in check, but our score clearly thinks we are actively mated\n{}",
                    self.get_board()
                );
            }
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
