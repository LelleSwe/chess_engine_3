use std::marker::PhantomData;

use crate::{
    board::Board,
    movegen::MoveGen,
    moves::{DefaultMoveList, Move, MoveList},
};

pub struct Engine<MG: MoveGen, ML: MoveList> {
    pub boards: Vec<Board>,
    pub movegens: Vec<Option<MG>>,
    pub ply_count: usize,
    phantom_ml: PhantomData<ML>,
}

impl<MG: MoveGen, ML: MoveList> Engine<MG, ML> {
    pub fn new() -> Self {
        Engine {
            boards: vec![Board::get_empty()],
            movegens: vec![None],
            ply_count: 0,
            phantom_ml: PhantomData,
        }
    }

    pub fn clear(&mut self) {
        self.boards.clear();
        self.movegens.clear();
        self.ply_count = 0;
    }

    pub fn set_board(&mut self, board: Board) {
        self.clear();
        self.boards.push(board);
        self.movegens.push(None);
    }

    pub fn make_move(&mut self, mov: Move) {
        let mut board = self.boards[self.ply_count].clone();

        board.make_move(mov);

        self.boards.push(board);
        self.movegens.push(None);
        self.ply_count += 1;
    }

    pub fn undo_move(&mut self) {
        self.boards.pop();
        self.movegens.pop();
        self.ply_count -= 1;
    }

    fn ensure_movegen(&mut self) {
        match &self.movegens[self.ply_count] {
            None => self.movegens[self.ply_count] = Some(MG::new(&self.boards[self.ply_count])),
            Some(_) => (),
        }
    }

    pub fn get_board<'a>(&'a self) -> &'a Board {
        self.boards.get(self.ply_count).unwrap()
    }

    pub fn add_wtime(&mut self, time: &str) -> Result<(), ()> {
        todo!()
    }
    pub fn add_btime(&mut self, time: &str) -> Result<(), ()> {
        todo!()
    }
    pub fn add_winc(&mut self, time: &str) -> Result<(), ()> {
        todo!()
    }
    pub fn add_binc(&mut self, time: &str) -> Result<(), ()> {
        todo!()
    }
    pub fn add_movestogo(&mut self, moves: &str) -> Result<(), ()> {
        todo!()
    }
    pub fn add_depth(&mut self, depth: &str) -> Result<(), ()> {
        todo!()
    }
    pub fn add_movetime(&mut self, movetime: &str) -> Result<(), ()> {
        todo!()
    }

    pub fn search(&mut self) {
        todo!()
    }

    pub fn perft<const DEBUG: bool, const BULK: bool>(&mut self, depth: u32) -> (i64, i64) {
        if !BULK {
            if depth == 0 {
                return (1, 1);
            }
        }
        self.ensure_movegen();
        let mut move_list = DefaultMoveList::new();
        let movegen = self
            .movegens
            .get_mut(self.ply_count)
            .unwrap()
            .as_mut()
            .unwrap();
        let board = &self.boards[self.ply_count];
        movegen.generate_moves(board, &mut move_list);

        if BULK {
            if depth == 1 {
                if DEBUG {
                    for mov in move_list.iter() {
                        println!("{} - {}", mov, 1);
                    }
                }
                let len = move_list.len() as i64;
                return (len, 1 + len);
            }
        }

        let mut tot = (0, 1);
        for mov in move_list.iter() {
            self.make_move(*mov);
            let res = self.perft::<false, BULK>(depth - 1);
            self.undo_move();
            if DEBUG {
                println!("{} - {}", mov, res.0);
            }

            tot.0 += res.0;
            tot.1 += res.1;
        }
        tot
    }
}
