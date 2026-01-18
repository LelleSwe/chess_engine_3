use crate::board::{Board, Player};

const MATERIALS: [i32; 5] = [100, 300, 300, 500, 900];

pub fn eval(board: &Board) -> i32 {
    let material_white = board.white_pawn.popcnt() as i32 * MATERIALS[0]
        + board.white_knight.popcnt() as i32 * MATERIALS[1]
        + board.white_bishop.popcnt() as i32 * MATERIALS[2]
        + board.white_rook.popcnt() as i32 * MATERIALS[3]
        + board.white_queen.popcnt() as i32 * MATERIALS[4];
    let material_black = board.black_pawn.popcnt() as i32 * MATERIALS[0]
        + board.black_knight.popcnt() as i32 * MATERIALS[1]
        + board.black_bishop.popcnt() as i32 * MATERIALS[2]
        + board.black_rook.popcnt() as i32 * MATERIALS[3]
        + board.black_queen.popcnt() as i32 * MATERIALS[4];

    (material_white - material_black)
        * match board.player {
            Player::White => 1,
            Player::Black => -1,
        }
}
