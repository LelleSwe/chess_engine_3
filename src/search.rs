use crate::{
    engine::Engine,
    eval::eval,
    movegen::{DefaultMoveGen, MoveGen},
    moves::{DefaultMoveList, Move, MoveList},
};

pub const CHECKMATE: i32 = -100_000;

pub struct SearchData;

impl<MG: MoveGen> Engine<MG> {
    pub fn search(&mut self) -> Move {
        self.ensure_movegen();
        let movegen = self.movegens.get(self.ply_count).unwrap().as_ref().unwrap();
        let board = self.boards.get(self.ply_count).unwrap();
        self.statis.calc_deadlines(board.player);

        let mut move_list = DefaultMoveList::new();
        movegen.generate_moves(board, &mut move_list);

        let mut depth = 0;
        let mut best_score = CHECKMATE;
        let mut best_move = Move::null();
        while !self.statis.soft_deadline_passed() {
            self.statis.set_depth(depth as u32);
            for mov in move_list.iter() {
                self.make_move(*mov);
                let score = Self::negate_score(self.alpha_beta(CHECKMATE, -CHECKMATE, depth - 1));
                self.undo_move();

                if score > best_score {
                    best_score = score;
                    self.statis.set_best_score(score);
                    best_move = *mov;
                }
            }

            depth += 1;
            self.statis.print_status();

            // if we already found mate then no need to continue
            if Self::is_mating_score(best_score) {
                break;
            }
        }

        self.statis.clear();
        best_move
    }

    pub fn alpha_beta(&mut self, alpha: i32, beta: i32, depth: i32) -> i32 {
        if self.statis.node_probe() {
            return alpha;
        }
        self.statis.increment_nodes();

        if depth <= 0 {
            return eval(self.get_board());
        }

        let mut alpha = alpha;
        self.ensure_movegen();
        let mut move_list = DefaultMoveList::new();
        {
            let movegen = self.get_movegen().unwrap();
            let board = self.get_board();
            movegen.generate_moves(board, &mut move_list);
        }

        let mut best_score = CHECKMATE;
        for mov in move_list.iter() {
            self.make_move(*mov);
            let score = Self::negate_score(self.alpha_beta(-beta, -alpha, depth - 1));
            self.undo_move();

            if score > alpha {
                alpha = score;
                if score > beta {
                    return score;
                }
            }
        }

        if best_score == CHECKMATE {
            best_score = match DefaultMoveGen::in_check(self.get_board()) {
                true => CHECKMATE,
                false => 0,
            }
        }

        best_score
    }

    pub fn gets_mated_score(score: i32) -> bool {
        score < CHECKMATE + 200
    }
    pub fn is_mating_score(score: i32) -> bool {
        score > -CHECKMATE - 200
    }

    pub fn negate_score(score: i32) -> i32 {
        let mut score = score;
        // delay opponent mates as long as possible
        if Self::gets_mated_score(score) {
            score += 1;
        }
        -score
    }
}
