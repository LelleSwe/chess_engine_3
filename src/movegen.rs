use std::{
    iter::Iterator,
    option::Option,
    simd::{prelude::SimdUint, u64x2, u64x4},
};

use crate::{
    bitboard::Bitboard,
    board::{ANTI_DIAGONALS, Board, Castle, DIAGONALS, FILES, Piece, Player, RANKS, Square},
    moves::{DefaultMoveList, Move, MoveList},
};

pub fn is_legal(mg: &MoveGen, board: &Board, mov: Move) -> bool {
    let mut mvl = DefaultMoveList::new();
    mg.generate_moves(board, &mut mvl);

    mvl.iter().any(|&e| e == mov)
}

#[derive(Clone, Copy)]
pub struct HypQuinMasks {
    pub diagonal: Bitboard,
    pub anti_diagonal: Bitboard,
    pub file: Bitboard,
    pub rank: Bitboard,
}
impl HypQuinMasks {
    const fn default() -> Self {
        HypQuinMasks {
            diagonal: Bitboard(0),
            anti_diagonal: Bitboard(0),
            file: Bitboard(0),
            rank: Bitboard(0),
        }
    }
}

pub const HYPQUINMASKS: [HypQuinMasks; 64] = {
    let mut ret: [HypQuinMasks; 64] = [HypQuinMasks::default(); 64];
    let mut row = 0i32;

    while row < 8 {
        let mut col = 0i32;
        while col < 8 {
            let mut masks = HypQuinMasks::default();
            let cur = Bitboard::from(Square::from((8 * row + col) as u8));
            masks.file = FILES[col as usize] ^ cur;
            masks.rank = RANKS[row as usize] ^ cur;
            let diagonal = {
                let mut bb = 0u64;
                let mut offset = -9i32;
                while offset < 7 {
                    offset += 1;
                    if row + offset < 0
                        || row + offset >= 8
                        || col + offset < 0
                        || col + offset >= 8
                    {
                        continue;
                    }

                    bb |= 1u64 << (8 * (row + offset) + (col + offset));
                }
                bb
            };
            let anti_diagonal = {
                let mut bb = 0u64;
                let mut offset = -9i32;
                while offset < 7 {
                    offset += 1;
                    if row - offset < 0
                        || row - offset >= 8
                        || col + offset < 0
                        || col + offset >= 8
                    {
                        continue;
                    }

                    bb |= 1u64 << (8 * (row - offset) + (col + offset));
                }
                bb
            };
            masks.diagonal = Bitboard(diagonal) ^ cur;
            masks.anti_diagonal = Bitboard(anti_diagonal) ^ cur;

            ret[cur.bitscan_lsb() as usize] = masks;
            col += 1;
        }
        row += 1;
    }
    ret
};

pub const KING_ATTACKS: [Bitboard; 64] = {
    let mut ret = [Bitboard(0); 64];
    let mut row = 0;
    while row < 8 {
        let mut col = 0;
        while col < 8 {
            let mut bb = Bitboard(0);
            let mut dx = -1i32;
            while dx < 2 {
                let mut dy = -2;
                while dy < 1 {
                    // increment first to avoid infinite loop
                    dy += 1;

                    if row + dx < 0
                        || row + dx >= 8
                        || col + dy < 0
                        || col + dy >= 8
                        || dy == dx && dx == 0
                    {
                        continue;
                    }
                    bb.0 |= 1u64 << (8 * (row + dx) + (col + dy));
                }
                dx += 1;
            }

            ret[(8 * row + col) as usize] = bb;
            col += 1;
        }
        row += 1;
    }
    ret
};

pub const KNIGHT_ATTACKS: [Bitboard; 64] = {
    let mut ret = [Bitboard(0); 64];
    let mut row = 0;
    let ranks: [i32; 8] = [1, 2, 2, 1, -1, -2, -2, -1];
    let files: [i32; 8] = [-2, -1, 1, 2, 2, 1, -1, -2];
    while row < 8 {
        let mut col = 0;
        while col < 8 {
            let mut bb = 0u64;
            let mut idx = -1;
            while idx < 7 {
                idx += 1;
                let ro = ranks[idx as usize];
                let fo = files[idx as usize];

                if row + ro >= 8 || row + ro < 0 || col + fo >= 8 || col + fo < 0 {
                    continue;
                }
                bb |= 1u64 << (8 * (row + ro) + col + fo);
            }
            ret[(8 * row + col) as usize] = Bitboard(bb);
            col += 1;
        }
        row += 1;
    }
    ret
};

pub const WHITE_PAWN_PUSHES: [Bitboard; 64] = {
    let mut ret = [Bitboard::default(); 64];
    let mut row = 1;

    while row < 7 {
        let mut col = 0;
        while col < 8 {
            let mut bb = 0;
            if row == 1 {
                bb |= 1u64 << (24 + col);
            }
            bb |= 1u64 << (8 * (row + 1) + col);
            ret[8 * row + col] = bb.into();
            col += 1;
        }
        row += 1;
    }
    ret
};

pub const BLACK_PAWN_PUSHES: [Bitboard; 64] = {
    let mut ret = [Bitboard::default(); 64];
    let mut row = 6;

    while row > 0 {
        let mut col = 0;
        while col < 8 {
            let mut bb = 0;
            if row == 6 {
                bb |= 1u64 << (32 + col);
            }
            bb |= 1u64 << (8 * (row - 1) + col);
            ret[8 * row + col] = bb.into();
            col += 1;
        }
        row -= 1;
    }
    ret
};

pub const WHITE_PAWN_ATTACKS: [Bitboard; 64] = {
    let mut ret = [Bitboard::default(); 64];
    let mut row = 0;

    while row < 7 {
        let mut col = 0;
        while col < 8 {
            let mut bb = 0;
            if col != 0 {
                bb |= 1u64 << (8 * (row + 1) + (col - 1));
            }
            if col != 7 {
                bb |= 1u64 << (8 * (row + 1) + (col + 1));
            }
            ret[8 * row + col] = bb.into();
            col += 1;
        }
        row += 1;
    }
    ret
};

pub const BLACK_PAWN_ATTACKS: [Bitboard; 64] = {
    let mut ret = [Bitboard::default(); 64];
    let mut row = 7;

    while row > 0 {
        let mut col = 0;
        while col < 8 {
            let mut bb = 0;
            if col != 0 {
                bb |= 1u64 << (8 * (row - 1) + (col - 1));
            }
            if col != 7 {
                bb |= 1u64 << (8 * (row - 1) + (col + 1));
            }
            ret[8 * row + col] = bb.into();
            col += 1;
        }
        row -= 1;
    }
    ret
};

pub const BETWEEN_SQUARES: [[Bitboard; 64]; 64] = {
    let mut ret = [[Bitboard(0); 64]; 64];

    let mut sq1 = 0;
    while sq1 < 64 {
        let mut sq2 = 0;
        while sq2 < 64 {
            let rank1 = sq1 / 8;
            let file1 = sq1 % 8;
            let rank2 = sq2 / 8;
            let file2 = sq2 % 8;
            let mut bb = 0u64;
            // same file
            if file1 == file2 {
                let bot = rank1.min(rank2);
                let top = rank1.max(rank2);

                let mut it = bot;
                while it <= top {
                    let pos = 1u64 << (8 * it + file1);

                    bb |= pos;
                    it += 1;
                }
            }
            // same rank
            if rank1 == rank2 {
                let bot = file1.min(file2);
                let top = file1.max(file2);

                let mut it = bot;
                while it <= top {
                    let pos = 1u64 << (8 * rank1 + it);

                    bb |= pos;
                    it += 1;
                }
            }
            // same diagonal
            if 7 - rank1 + file1 == 7 - rank2 + file2 {
                let bot = file1.min(file2);
                let top = file1.max(file2);
                let rank = rank1.min(rank2);

                let mut it = bot;
                while it <= top {
                    let pos = 1u64 << (8 * (rank + it - bot) + it);

                    bb |= pos;
                    it += 1;
                }
            }
            // same anti-diagonal
            if rank1 + file1 == rank2 + file2 {
                let bot = file1.min(file2);
                let top = file1.max(file2);

                let mut it = bot;
                while it <= top {
                    let pos = 1u64 << (8 * (rank1.max(rank2) + bot - it) + it);

                    bb |= pos;
                    it += 1;
                }
            }

            ret[8 * rank1 + file1][8 * rank2 + file2] = Bitboard(bb);

            sq2 += 1;
        }
        sq1 += 1;
    }
    ret
};

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MoveGen {
    /// locations of pinned pieces
    pub pinned: Bitboard,
    /// all attacks from opponent
    pub threatened: Bitboard,
    /// if piece is pinned, outline its moveable squares
    pub file_pin: Bitboard,
    pub rank_pin: Bitboard,
    pub diag_pin: Bitboard,
    pub anti_pin: Bitboard,
    /// how many pieces are checking king,
    /// if more than 2 then king only legal move
    pub checkcnt: u8,
    /// where are checking pieces
    pub checkers: Bitboard,
    /// if sliding piece is checking, then outline its path. Needed to determine legal blocking
    /// moves.
    pub checkslide: Bitboard,
}

impl MoveGen {
    /// sets internal bitboards for threatened squares, pinned pieces and checking pieces.
    /// Only for sliding pieces. Also kinda breaks SRP to have all in one function, but saves on
    /// hyperbola_quintessence calls so idk let's do it that way
    fn gen_king_pinned_checked_threatened(&mut self, board: &Board) {
        let king_bb = board.get_kings::<false>();
        // otherwise the king can "block" a sliding
        // piece attack against a square behind it,
        // thinking it's a legal escape route
        let occ = board.get_all() & !king_bb;
        let king = Square::from(king_bb);

        let diagmask = HYPQUINMASKS[king as usize].diagonal;
        let antimask = HYPQUINMASKS[king as usize].anti_diagonal;
        let rankmask = HYPQUINMASKS[king as usize].rank;
        let filemask = HYPQUINMASKS[king as usize].file;
        let (ropm, rs) = Self::pre_hyprank(occ, king_bb, rankmask);
        let mut king_rays = Self::hyperbola4(
            [occ, occ, occ, ropm.0],
            [king_bb, king_bb, king_bb, ropm.1],
            [diagmask, antimask, filemask, ropm.2],
        );
        king_rays[3] = Self::post_hyprank(king_rays[3], rs);

        let (king_diag, king_anti, king_file, king_rank) =
            (king_rays[0], king_rays[1], king_rays[2], king_rays[3]);

        // tested both, and for some reason baking the queens into rooks/bishops instead of running
        // it on it's own with hyperbola4 is faster.
        // Maybe instruction cache is doing something?
        // Was 184m -> 189m nps.
        for rook_bb in board.get_rooks::<true>() | board.get_queens::<true>() {
            let rook_pos = Square::from(rook_bb);
            let rankmask = HYPQUINMASKS[rook_pos as usize].rank;
            let filemask = HYPQUINMASKS[rook_pos as usize].file;

            let (ropm, rs) = Self::pre_hyprank(occ, rook_bb, rankmask);
            let mut rook_rays =
                Self::hyperbola2([occ, ropm.0], [rook_bb, ropm.1], [filemask, ropm.2]);
            rook_rays[1] = Self::post_hyprank(rook_rays[1], rs);
            let (rook_file, rook_rank) = (rook_rays[0], rook_rays[1]);

            let comb_file = rook_file & king_file;
            let comb_rank = rook_rank & king_rank;

            self.threatened |= rook_file;
            self.threatened |= rook_rank;
            if (rook_file & king_bb).into() {
                self.checkers |= rook_bb;
                self.checkslide |=
                    rook_file & king_file & BETWEEN_SQUARES[king as usize][rook_pos as usize];
                self.checkcnt += 1;
            }
            if (rook_rank & king_bb).into() {
                self.checkers |= rook_bb;
                self.checkslide |=
                    rook_rank & king_rank & BETWEEN_SQUARES[king as usize][rook_pos as usize];
                self.checkcnt += 1;
            }

            if comb_file != Bitboard(0) {
                self.pinned |= comb_file;
                self.file_pin |= BETWEEN_SQUARES[king as usize][rook_pos as usize];
            }
            if comb_rank != Bitboard(0) {
                self.pinned |= comb_rank;
                self.rank_pin |= BETWEEN_SQUARES[king as usize][rook_pos as usize];
            }
        }
        for bishop_bb in board.get_bishops::<true>() | board.get_queens::<true>() {
            let bishop_pos = Square::from(bishop_bb);
            let diagmask = HYPQUINMASKS[bishop_pos as usize].diagonal;
            let antimask = HYPQUINMASKS[bishop_pos as usize].anti_diagonal;

            let bishop_rays =
                Self::hyperbola2([occ, occ], [bishop_bb, bishop_bb], [diagmask, antimask]);
            let (bishop_diag, bishop_anti) = (bishop_rays[0], bishop_rays[1]);
            let comb_diag = bishop_diag & king_diag;
            let comb_anti = bishop_anti & king_anti;

            self.threatened |= bishop_diag;
            self.threatened |= bishop_anti;
            if (bishop_diag & king_bb).into() {
                self.checkers |= bishop_bb;
                self.checkslide |=
                    bishop_diag & king_diag & BETWEEN_SQUARES[king as usize][bishop_pos as usize];
                self.checkcnt += 1;
            }
            if (bishop_anti & king_bb).into() {
                self.checkers |= bishop_bb;
                self.checkslide |=
                    bishop_anti & king_anti & BETWEEN_SQUARES[king as usize][bishop_pos as usize];
                self.checkcnt += 1;
            }

            if comb_diag != Bitboard(0) {
                self.pinned |= comb_diag;
                self.diag_pin |= BETWEEN_SQUARES[king as usize][bishop_pos as usize];
            }
            if comb_anti != Bitboard(0) {
                self.pinned |= comb_anti;
                self.anti_pin |= BETWEEN_SQUARES[king as usize][bishop_pos as usize];
            }
        }
    }

    fn gen_king_check_threatened_nonslide(&mut self, board: &Board) {
        let king = board.get_kings::<false>();
        for knight in board.get_knights::<true>() {
            let att = KNIGHT_ATTACKS[knight.bitscan_lsb() as usize];

            self.threatened |= att;
            if (att & king).into() {
                self.checkcnt += 1;
                self.checkers |= knight;
            }
        }

        // kings a bit simpler :P
        {
            let att = KING_ATTACKS[board.get_kings::<true>().bitscan_lsb() as usize];
            self.threatened |= att;
        }

        // pawns :sob:
        if !bool::from(board.player) {
            for pawn in board.black[0] {
                let att = BLACK_PAWN_ATTACKS[pawn.bitscan_lsb() as usize];
                self.threatened |= att;
                if (att & king).into() {
                    self.checkcnt += 1;
                    self.checkers |= pawn;
                }
            }
        } else {
            for pawn in board.white[0] {
                let att = WHITE_PAWN_ATTACKS[pawn.bitscan_lsb() as usize];
                self.threatened |= att;
                if (att & king).into() {
                    self.checkcnt += 1;
                    self.checkers |= pawn;
                }
            }
        }
    }

    pub fn pin_mask(&self, pos: Bitboard, goto: Bitboard) -> Bitboard {
        if self.pinned & pos == Bitboard(0) {
            return goto;
        }

        if pos & self.file_pin != Bitboard(0) {
            return self.file_pin & goto;
        }
        if pos & self.rank_pin != Bitboard(0) {
            return self.rank_pin & goto;
        }
        if pos & self.diag_pin != Bitboard(0) {
            return self.diag_pin & goto;
        }
        if pos & self.anti_pin != Bitboard(0) {
            return self.anti_pin & goto;
        }

        goto
        // panic!("Piece was pinned but didn't overlap any pin move squares");
    }

    pub const fn hyperbola_quintessence(occ: Bitboard, sq: Bitboard, mask: Bitboard) -> Bitboard {
        let mask = mask.get();
        let occ = occ.get();
        let bm = sq.get();

        let (mut f, mut r);
        f = occ & mask;
        r = f.swap_bytes();
        f -= bm;
        r -= bm.swap_bytes();
        f ^= r.swap_bytes();
        f &= mask;
        f.into()
    }

    pub fn hyperbola2(occ: [Bitboard; 2], sq: [Bitboard; 2], mask: [Bitboard; 2]) -> [Bitboard; 2] {
        let occ = u64x2::from_array(occ.map(|e| e.get()));
        let sq = u64x2::from_array(sq.map(|e| e.get()));
        let mask = u64x2::from_array(mask.map(|e| e.get()));

        let (mut f, mut r);
        f = occ & mask;
        r = f.swap_bytes();
        f -= sq;
        r -= sq.swap_bytes();
        f ^= r.swap_bytes();
        f &= mask;
        f.to_array().map(|e| Bitboard(e))
    }

    pub fn hyperbola4(occ: [Bitboard; 4], sq: [Bitboard; 4], mask: [Bitboard; 4]) -> [Bitboard; 4] {
        let occ = u64x4::from_array(occ.map(|e| e.get()));
        let sq = u64x4::from_array(sq.map(|e| e.get()));
        let mask = u64x4::from_array(mask.map(|e| e.get()));

        let (mut f, mut r);
        f = occ & mask;
        r = f.swap_bytes();
        f -= sq;
        r -= sq.swap_bytes();
        f ^= r.swap_bytes();
        f &= mask;
        f.to_array().map(|e| Bitboard(e))
    }

    pub fn pre_hyprank(
        occ: Bitboard,
        sq: Bitboard,
        mask: Bitboard,
    ) -> ((Bitboard, Bitboard, Bitboard), u32) {
        let ridx = sq.bitscan_lsb() / 8;
        let (mut oc, mut pc);
        oc = occ.get() & mask.get();
        oc >>= ridx * 8;
        pc = sq.get();
        pc >>= ridx * 8;
        oc *= 0x0101010101010101u64;
        pc *= 0x0101010101010101u64;
        oc &= 0x8040201008040201u64;
        pc &= 0x8040201008040201u64;
        let file = sq.bitscan_lsb() % 8;
        let diag_pos = 8 * file + file;
        let mask2 = HYPQUINMASKS[diag_pos as usize].diagonal;

        ((Bitboard(oc), Bitboard(pc), mask2), ridx)
    }
    pub fn post_hyprank(hyp: Bitboard, shift: u32) -> Bitboard {
        let mut hyp = hyp.get();
        hyp *= 0x0101010101010101u64;
        hyp /= 0x0100000000000000u64;
        hyp <<= shift * 8;
        hyp.into()
    }

    pub fn hyperbola_quintessence_rank(occ: Bitboard, sq: Bitboard, mask: Bitboard) -> Bitboard {
        let ridx = sq.bitscan_lsb() / 8;
        let (mut oc, mut pc);
        oc = occ.get() & mask.get();
        oc >>= ridx * 8;
        pc = sq.get();
        pc >>= ridx * 8;
        oc *= 0x0101010101010101u64;
        pc *= 0x0101010101010101u64;
        oc &= 0x8040201008040201u64;
        pc &= 0x8040201008040201u64;
        let file = sq.bitscan_lsb() % 8;
        let diag_pos = 8 * file + file;
        let mut hyp = Self::hyperbola_quintessence(
            oc.into(),
            pc.into(),
            HYPQUINMASKS[diag_pos as usize].diagonal,
        )
        .get();
        hyp *= 0x0101010101010101u64;
        hyp /= 0x0100000000000000u64;
        hyp <<= ridx * 8;
        hyp.into()
    }

    #[inline(always)]
    pub fn hyperbola_either<const DIR: char>(
        occ: Bitboard,
        sq: Bitboard,
        mask: Bitboard,
    ) -> Bitboard {
        match DIR {
            'r' => Self::hyperbola_quintessence_rank(occ, sq, mask),
            _ => Self::hyperbola_quintessence(occ, sq, mask),
        }
    }

    pub fn rook_attacks<const OPPONENT: bool>(&self, board: &Board) -> Bitboard {
        let rooks = board.get_rooks::<OPPONENT>();
        let mut ret = Bitboard::default();
        let all = board.get_all();
        for rook in rooks {
            let rankmask = HYPQUINMASKS[rook.bitscan_lsb() as usize].rank;
            let filemask = HYPQUINMASKS[rook.bitscan_lsb() as usize].file;
            let (ropm, rs) = Self::pre_hyprank(all, rook, rankmask);
            let mut goto_comb = Self::hyperbola2([all, ropm.0], [rook, ropm.1], [filemask, ropm.2]);
            goto_comb[1] = Self::post_hyprank(goto_comb[1], rs);
            let goto_comb = goto_comb.into_iter().reduce(|a, b| a | b).unwrap();

            ret |= goto_comb;
        }

        ret
    }

    pub fn rook_moves<T: MoveList, const NO_PUSH: bool>(
        &self,
        board: &Board,
        move_list: &mut T,
        mask: Bitboard,
    ) -> u64 {
        // if more than 2 checkers, then only king moves legal
        if self.checkcnt >= 2 {
            return 0;
        }
        let mut count = 0;
        let rooks = board.get_rooks::<false>();
        let all = board.get_all();

        for rook in rooks {
            let rankmask = HYPQUINMASKS[rook.bitscan_lsb() as usize].rank;
            let filemask = HYPQUINMASKS[rook.bitscan_lsb() as usize].file;
            let (ropm, rs) = Self::pre_hyprank(all, rook, rankmask);
            let mut goto_comb = Self::hyperbola2([all, ropm.0], [rook, ropm.1], [filemask, ropm.2]);
            goto_comb[1] = Self::post_hyprank(goto_comb[1], rs);
            let goto_comb = goto_comb.into_iter().reduce(|a, b| a | b).unwrap()
                & !board.get_combineds::<false>();

            let mut goto = self.pin_mask(rook, goto_comb);
            if self.checkcnt != 0 {
                goto &= self.checkers | self.checkslide;
            }
            let tot = goto & mask;
            if !NO_PUSH {
                for to in tot {
                    let mov = Move::new(Square::from(rook), Square::from(to));
                    move_list.push(mov);
                }
            } else {
                count += tot.popcnt();
            }
        }
        count as u64
    }

    pub fn bishop_attacks<const OPPONENT: bool>(&self, board: &Board) -> Bitboard {
        let bishops = board.get_bishops::<OPPONENT>();
        let mut ret = Bitboard::default();
        let all = board.get_all();
        for bishop in bishops {
            let diagmask = HYPQUINMASKS[bishop.bitscan_lsb() as usize].diagonal;
            let antimask = HYPQUINMASKS[bishop.bitscan_lsb() as usize].anti_diagonal;
            let goto_comb = Self::hyperbola2([all, all], [bishop, bishop], [diagmask, antimask])
                .into_iter()
                .reduce(|a, b| a | b)
                .unwrap();

            ret |= goto_comb;
        }

        ret
    }

    pub fn bishop_moves<T: MoveList, const NO_PUSH: bool>(
        &self,
        board: &Board,
        move_list: &mut T,
        mask: Bitboard,
    ) -> u64 {
        // if more than 2 checkers, then only king moves legal
        if self.checkcnt >= 2 {
            return 0;
        }
        let mut count = 0;
        let bishops = board.get_bishops::<false>();
        let all = board.get_all();

        for bishop in bishops {
            let diagmask = HYPQUINMASKS[bishop.bitscan_lsb() as usize].diagonal;
            let antimask = HYPQUINMASKS[bishop.bitscan_lsb() as usize].anti_diagonal;
            let goto_comb = Self::hyperbola2([all, all], [bishop, bishop], [diagmask, antimask])
                .into_iter()
                .reduce(|a, b| a | b)
                .unwrap()
                & !board.get_combineds::<false>();

            let mut goto = self.pin_mask(bishop, goto_comb);
            if self.checkcnt != 0 {
                goto &= self.checkers | self.checkslide;
            }
            let tot = goto & mask;
            if !NO_PUSH {
                for to in tot {
                    let mov = Move::new(Square::from(bishop), Square::from(to));
                    move_list.push(mov);
                }
            } else {
                count += tot.popcnt();
            }
        }
        count as u64
    }

    fn queen_attacks<const OPPONENT: bool>(&self, board: &Board) -> Bitboard {
        let queens = board.get_queens::<OPPONENT>();
        let mut ret = Bitboard::default();
        let all = board.get_all();
        for queen in queens {
            let diagmask = HYPQUINMASKS[queen.bitscan_lsb() as usize].diagonal;
            let antimask = HYPQUINMASKS[queen.bitscan_lsb() as usize].anti_diagonal;
            let rankmask = HYPQUINMASKS[queen.bitscan_lsb() as usize].rank;
            let filemask = HYPQUINMASKS[queen.bitscan_lsb() as usize].file;
            let (ropm, rs) = Self::pre_hyprank(all, queen, rankmask);
            let mut goto_comb = Self::hyperbola4(
                [all, all, all, ropm.0],
                [queen, queen, queen, ropm.1],
                [diagmask, antimask, filemask, ropm.2],
            );
            goto_comb[3] = Self::post_hyprank(goto_comb[3], rs);
            let goto_comb = goto_comb.into_iter().reduce(|a, b| a | b).unwrap();

            ret |= goto_comb;
        }

        ret
    }

    pub fn queen_moves<T: MoveList, const NO_PUSH: bool>(
        &self,
        board: &Board,
        move_list: &mut T,
        mask: Bitboard,
    ) -> u64 {
        // if more than 2 checkers, then only king moves legal
        if self.checkcnt >= 2 {
            return 0;
        }
        let mut count = 0;
        let queens = board.get_queens::<false>();
        let all = board.get_all();

        for queen in queens {
            let diagmask = HYPQUINMASKS[queen.bitscan_lsb() as usize].diagonal;
            let antimask = HYPQUINMASKS[queen.bitscan_lsb() as usize].anti_diagonal;
            let rankmask = HYPQUINMASKS[queen.bitscan_lsb() as usize].rank;
            let filemask = HYPQUINMASKS[queen.bitscan_lsb() as usize].file;
            let (ropm, rs) = Self::pre_hyprank(all, queen, rankmask);
            let mut goto_comb = Self::hyperbola4(
                [all, all, all, ropm.0],
                [queen, queen, queen, ropm.1],
                [diagmask, antimask, filemask, ropm.2],
            );
            goto_comb[3] = Self::post_hyprank(goto_comb[3], rs);
            let goto_comb = goto_comb.into_iter().reduce(|a, b| a | b).unwrap()
                & !board.get_combineds::<false>();

            let mut goto = self.pin_mask(queen, goto_comb);
            if self.checkcnt != 0 {
                goto &= self.checkers | self.checkslide;
            }
            let tot = goto & mask;
            if !NO_PUSH {
                for to in tot {
                    let mov = Move::new(Square::from(queen), Square::from(to));
                    move_list.push(mov);
                }
            } else {
                count += tot.popcnt();
            }
        }
        count as u64
    }

    pub fn knight_attacks<const OPPONENT: bool>(&self, board: &Board) -> Bitboard {
        let mut ret = Bitboard(0);
        for knight in board.get_knights::<OPPONENT>() {
            ret |= KNIGHT_ATTACKS[knight.bitscan_lsb() as usize];
        }
        ret
    }

    pub fn knight_moves<T: MoveList, const NO_PUSH: bool>(
        &self,
        board: &Board,
        move_list: &mut T,
        mask: Bitboard,
    ) -> u64 {
        // if more than 2 checkers, then only king moves legal
        if self.checkcnt >= 2 {
            return 0;
        }
        let mut count = 0;
        let knights = board.get_knights::<false>();
        for knight in knights {
            let mut goto =
                KNIGHT_ATTACKS[knight.bitscan_lsb() as usize] & !board.get_combineds::<false>();

            goto = self.pin_mask(knight, goto);

            if self.checkcnt != 0 {
                goto &= self.checkers | self.checkslide;
            }

            let tot = goto & mask;
            if !NO_PUSH {
                for to in tot {
                    let mov = Move::new(knight.into(), to.into());
                    move_list.push(mov);
                }
            } else {
                count += tot.popcnt();
            }
        }
        count as u64
    }

    pub fn pawn_attacks<const OPPONENT: bool>(&self, board: &Board) -> Bitboard {
        let mut ret = 0;
        if (board.player.into() && OPPONENT) || (!bool::from(board.player) && !OPPONENT) {
            ret |= (board.white[0] & !FILES[0]).get() << 7;
            ret |= (board.white[0] & !FILES[7]).get() << 9;
        } else {
            ret |= (board.black[0] & !FILES[0]).get() >> 9;
            ret |= (board.black[0] & !FILES[7]).get() >> 7;
        }
        ret.into()
    }

    pub fn pawn_quiets<T: MoveList, const NO_PUSH: bool>(
        &self,
        board: &Board,
        move_list: &mut T,
    ) -> u64 {
        // if more than 2 checkers, then only king moves legal
        if self.checkcnt >= 2 {
            return 0;
        }
        let mut count = 0;
        let all = board.white_combined | board.black_combined;
        if board.player == Player::White {
            let mut pawns = board.white[0] & !RANKS[6];
            pawns &= !(self.rank_pin | self.diag_pin | self.anti_pin);
            let mut single_push = pawns;
            single_push &= (!all) >> 8;
            single_push <<= 8;

            let mut double_push = pawns & RANKS[1];
            double_push &= (!all) >> 8;
            double_push &= (!all) >> 16;
            double_push <<= 16;

            if self.checkcnt > 0 {
                single_push &= self.checkslide;
                double_push &= self.checkslide;
            }

            if !NO_PUSH {
                for bb in single_push {
                    let sq = Square::from(bb);
                    move_list.push(Move::new((sq as u8 - 8).into(), sq));
                }
                for bb in double_push {
                    let sq = Square::from(bb);
                    move_list.push(Move::new((sq as u8 - 16).into(), sq));
                }
            } else {
                count += single_push.popcnt();
                count += double_push.popcnt();
            }
        } else {
            let mut pawns = board.black[0] & !RANKS[1];
            pawns &= !(self.rank_pin | self.diag_pin | self.anti_pin);
            let mut single_push = pawns;
            single_push &= (!all) << 8;
            single_push >>= 8;

            let mut double_push = pawns & RANKS[6];
            double_push &= (!all) << 8;
            double_push &= (!all) << 16;
            double_push >>= 16;

            if self.checkcnt > 0 {
                single_push &= self.checkslide;
                double_push &= self.checkslide;
            }

            if !NO_PUSH {
                for bb in single_push {
                    let sq = Square::from(bb);
                    move_list.push(Move::new((sq as u8 + 8).into(), sq));
                }
                for bb in double_push {
                    let sq = Square::from(bb);
                    move_list.push(Move::new((sq as u8 + 16).into(), sq));
                }
            } else {
                count += single_push.popcnt();
                count += double_push.popcnt();
            }
        }
        count as u64
    }

    pub fn promotions<T: MoveList, const NO_PUSH: bool>(
        &self,
        board: &Board,
        move_list: &mut T,
    ) -> u64 {
        // if more than 2 checkers, then only king moves legal
        if self.checkcnt >= 2 {
            return 0;
        }
        let mut count = 0;
        let pushes = if board.player.into() {
            &BLACK_PAWN_PUSHES
        } else {
            &WHITE_PAWN_PUSHES
        };
        let attacks = if board.player.into() {
            &BLACK_PAWN_ATTACKS
        } else {
            &WHITE_PAWN_ATTACKS
        };
        let rank_prom = if board.player.into() {
            RANKS[1]
        } else {
            RANKS[6]
        };

        let promote_push = |move_list: &mut T, from, to| {
            move_list.push(Move::newp(from, to, Piece::Knight));
            move_list.push(Move::newp(from, to, Piece::Bishop));
            move_list.push(Move::newp(from, to, Piece::Rook));
            move_list.push(Move::newp(from, to, Piece::Queen));
        };
        let mask = if self.checkcnt != 0 {
            self.checkers | self.checkslide
        } else {
            Bitboard::full()
        };
        let get_mask = |lookup: &[Bitboard; 64], pos| {
            self.pin_mask(
                pos,
                lookup[pos.bitscan_lsb() as usize] & !board.get_combineds::<false>(),
            ) & mask
        };
        for pawn in board.get_pawns::<false>() & rank_prom {
            for att in get_mask(attacks, pawn) & board.get_combineds::<true>() {
                if !NO_PUSH {
                    promote_push(move_list, pawn.into(), att.into());
                } else {
                    count += 4;
                }
            }
            for pus in get_mask(pushes, pawn) & !board.get_all() {
                if !NO_PUSH {
                    promote_push(move_list, pawn.into(), pus.into());
                } else {
                    count += 4;
                }
            }
        }
        count
    }

    pub fn pawn_captures<T: MoveList, const NO_PUSH: bool>(
        &self,
        board: &Board,
        move_list: &mut T,
    ) -> u64 {
        // if more than 2 checkers, then only king moves legal
        if self.checkcnt >= 2 {
            return 0;
        }
        let mut count = 0;
        let rank_prom = if board.player.into() {
            RANKS[1]
        } else {
            RANKS[6]
        };
        if board.player == Player::White {
            let mut pawns = board.white[0] & !FILES[7] & !rank_prom;
            pawns &= !(self.rank_pin | self.file_pin | self.anti_pin);
            pawns <<= 9;
            pawns &= board.black_combined;
            if self.checkcnt > 0 {
                pawns &= self.checkers;
            }

            if !NO_PUSH {
                for pawn in pawns {
                    let sq = Square::from(pawn);
                    move_list.push(Move::new((sq as u8 - 9).into(), sq));
                }
            } else {
                count += pawns.popcnt();
            }

            let mut pawns = board.white[0] & !FILES[0] & !rank_prom;
            pawns &= !(self.file_pin | self.rank_pin | self.diag_pin);
            pawns <<= 7;
            pawns &= board.black_combined;
            if self.checkcnt > 0 {
                pawns &= self.checkers;
            }

            if !NO_PUSH {
                for pawn in pawns {
                    let sq = Square::from(pawn);
                    move_list.push(Move::new((sq as u8 - 7).into(), sq));
                }
            } else {
                count += pawns.popcnt();
            }
        } else {
            let mut pawns = board.black[0] & !FILES[7] & !rank_prom;
            pawns &= !(self.file_pin | self.rank_pin | self.diag_pin);
            pawns >>= 7;
            pawns &= board.white_combined;
            if self.checkcnt > 0 {
                pawns &= self.checkers;
            }

            if !NO_PUSH {
                for pawn in pawns {
                    let sq = Square::from(pawn);
                    move_list.push(Move::new((sq as u8 + 7).into(), sq));
                }
            } else {
                count += pawns.popcnt();
            }

            let mut pawns = board.black[0] & !FILES[0] & !rank_prom;
            pawns &= !(self.rank_pin | self.file_pin | self.anti_pin);
            pawns >>= 9;
            pawns &= board.white_combined;
            if self.checkcnt > 0 {
                pawns &= self.checkers;
            }

            if !NO_PUSH {
                for pawn in pawns {
                    let sq = Square::from(pawn);
                    move_list.push(Move::new((sq as u8 + 9).into(), sq));
                }
            } else {
                count += pawns.popcnt();
            }
        }

        let mask = if self.checkcnt != 0 {
            self.checkers | self.checkslide
        } else {
            Bitboard::full()
        };
        let attacks = if board.player.into() {
            &BLACK_PAWN_ATTACKS
        } else {
            &WHITE_PAWN_ATTACKS
        };
        let potpawn = if board.player == Player::White {
            let left = (board.enp_square & !FILES[0]) >> 9;
            let right = (board.enp_square & !FILES[7]) >> 7;
            (left | right) & board.white[0]
        } else {
            let left = (board.enp_square & !FILES[0]) << 7;
            let right = (board.enp_square & !FILES[7]) << 9;
            (left | right) & board.black[0]
        };

        for pawn in potpawn {
            // en passant pins are holy complicated
            'may_passant: {
                // if no en passant, then no en passant
                if attacks[pawn.bitscan_lsb() as usize] & board.enp_square == Bitboard(0) {
                    break 'may_passant;
                }
                // if pawn is pinned filewise, no en passant
                if (pawn & self.file_pin).into() {
                    break 'may_passant;
                }
                let passed = if board.player.into() {
                    (board.enp_square.get() << 8).into()
                } else {
                    (board.enp_square.get() >> 8).into()
                };
                // if checked and enp not blocking, then no en passant
                if mask & (board.enp_square | passed) == Bitboard(0) {
                    break 'may_passant;
                }
                let rank = if board.player.into() {
                    &RANKS[3]
                } else {
                    &RANKS[4]
                };

                // if the passed pawn is "pinned" along a diagonal/anti-diagonal, then no en
                // passant
                if ((self.diag_pin | self.anti_pin) & passed).into() {
                    break 'may_passant;
                }

                // if we are pinned along the opposite diagonal we're moving in, then no en
                // passant
                let dpin = DIAGONALS[pawn.bitscan_lsb() as usize] & (pawn | board.enp_square);
                let apin = ANTI_DIAGONALS[pawn.bitscan_lsb() as usize] & (pawn | board.enp_square);
                let dpind = dpin.popcnt() < 2
                    && (board.get_kings::<false>() & self.diag_pin).into()
                    && (self.diag_pin & pawn).into();

                let apind = apin.popcnt() < 2
                    && (board.get_kings::<false>() & self.anti_pin).into()
                    && (self.anti_pin & pawn).into();
                if (dpind || apind).into() {
                    break 'may_passant;
                }

                // if pawn and passed pawn are the only blockers for a rook/queen attacking the
                // king along a rank, then even though not a pin still not legal because pin-like behaviour.
                let cleared = board.get_all() & !passed & !pawn;
                let king = board.get_kings::<false>();
                let att = Self::hyperbola_either::<'r'>(cleared, king, *rank);
                if (att & (board.get_rooks::<true>() | board.get_queens::<true>())).into()
                    && (att & pawn).into()
                {
                    break 'may_passant;
                }

                if !NO_PUSH {
                    let mov = Move::new(pawn.into(), board.enp_square.into());
                    move_list.push(mov);
                } else {
                    count += 1;
                }
            }
        }
        count as u64
    }
    pub fn pawn_moves<T: MoveList, const NO_PUSH: bool>(
        &self,
        board: &Board,
        move_list: &mut T,
    ) -> u64 {
        let mut count = 0;
        // only cost like 6ns to do this instead of code duplication
        count += self.pawn_quiets::<T, NO_PUSH>(board, move_list);
        count += self.pawn_captures::<T, NO_PUSH>(board, move_list);
        count += self.promotions::<T, NO_PUSH>(board, move_list);
        count
    }

    fn castle_moves<T: MoveList, const NO_PUSH: bool>(
        &self,
        board: &Board,
        move_list: &mut T,
    ) -> u64 {
        const WHITE_SHORT: Bitboard = Bitboard::from(Square::F1) | Bitboard::from(Square::G1);
        const WHITE_LONG: Bitboard =
            Bitboard::from(Square::B1) | Bitboard::from(Square::C1) | Bitboard::from(Square::D1);
        const BLACK_SHORT: Bitboard = Bitboard::from(Square::F8) | Bitboard::from(Square::G8);
        const BLACK_LONG: Bitboard =
            Bitboard::from(Square::B8) | Bitboard::from(Square::C8) | Bitboard::from(Square::D8);

        // if more than 2 checkers, then only king moves legal
        if self.checkcnt >= 2 {
            return 0;
        }
        let mut count = 0;
        'castle: {
            if board.player.into() {
                if board.black_castle == Castle::NoCastle {
                    break 'castle;
                }

                if board.black_castle.has_short()
                    && (board.get_all() & BLACK_SHORT == Bitboard(0))
                    && (self.threatened & (BLACK_SHORT | board.black[5]) == Bitboard(0))
                {
                    if !NO_PUSH {
                        let mov = Move::new(Square::E8, Square::G8);
                        move_list.push(mov);
                    } else {
                        count += 1;
                    }
                }
                if board.black_castle.has_long()
                    && (board.get_all() & BLACK_LONG == Bitboard(0))
                    && (self.threatened
                        & ((BLACK_LONG & !Bitboard::from(Square::B8)) | board.black[5])
                        == Bitboard(0))
                {
                    if !NO_PUSH {
                        let mov = Move::new(Square::E8, Square::C8);
                        move_list.push(mov);
                    } else {
                        count += 1;
                    }
                }
            } else {
                if board.white_castle == Castle::NoCastle {
                    break 'castle;
                }
                if board.white_castle.has_short()
                    && (board.get_all() & WHITE_SHORT == Bitboard(0))
                    && (self.threatened & (WHITE_SHORT | board.white[5]) == Bitboard(0))
                {
                    if !NO_PUSH {
                        let mov = Move::new(Square::E1, Square::G1);
                        move_list.push(mov);
                    } else {
                        count += 1;
                    }
                }
                if board.white_castle.has_long()
                    && (board.get_all() & WHITE_LONG == Bitboard(0))
                    && (self.threatened
                        & ((WHITE_LONG & !Bitboard::from(Square::B1)) | board.white[5])
                        == Bitboard(0))
                {
                    if !NO_PUSH {
                        let mov = Move::new(Square::E1, Square::C1);
                        move_list.push(mov);
                    } else {
                        count += 1;
                    }
                }
            }
        }
        count as u64
    }

    pub fn king_attacks<const OPPONENT: bool>(&self, board: &Board) -> Bitboard {
        KING_ATTACKS[board.get_kings::<OPPONENT>().bitscan_lsb() as usize]
    }

    // this will be complicated :P
    pub fn king_moves<T: MoveList, const NO_PUSH: bool>(
        &self,
        board: &Board,
        move_list: &mut T,
        mask: Bitboard,
    ) -> u64 {
        let king = board.get_kings::<false>().bitscan_lsb() as u8;
        let att = KING_ATTACKS[king as usize] & !self.threatened & !board.get_combineds::<false>();
        let tot = att & mask;
        if !NO_PUSH {
            for to in tot {
                let mov = Move::new(king.into(), to.into());
                move_list.push(mov);
            }
            0
        } else {
            tot.popcnt() as u64
        }
    }

    /// (white, black)
    fn seers(
        board: &Board,
        sq: Square,
        occ: Bitboard,
        // warr: &mut ArrayVec<(i16, Bitboard), 8>,
        // barr: &mut ArrayVec<(i16, Bitboard), 8>,
    ) -> Bitboard {
        // const VALUES: [i16; 6] = [100, 300, 300, 500, 900, 0];
        let mut ret = Bitboard(0);
        // pawns
        ret |= BLACK_PAWN_ATTACKS[sq as usize] & board.white[0];
        ret |= WHITE_PAWN_ATTACKS[sq as usize] & board.black[0];

        // knights
        ret |= KNIGHT_ATTACKS[sq as usize] & (board.white[1] | board.black[1]);

        let all = board.get_all();
        let bb = Bitboard::from(sq);
        let masks = HYPQUINMASKS[sq as usize];
        let (ropm, rs) = Self::pre_hyprank(all, bb, masks.rank);
        let [file, diag, anti, mut rank] = Self::hyperbola4(
            [all, all, all, ropm.0],
            [bb, bb, bb, ropm.1],
            [masks.file, masks.diagonal, masks.anti_diagonal, ropm.2],
        );
        rank = Self::post_hyprank(rank, rs);
        // rank/file slider
        let rq = board.white[3] | board.black[3] | board.white[4] | board.black[4];
        ret |= rq & rank;

        ret |= rq & file;

        // diag/anti slider
        let bq = board.white[2] | board.black[2] | board.white[4] | board.black[4];
        ret |= bq & diag;
        ret |= bq & anti;

        let kings = board.white[5] | board.black[5];
        ret |= KING_ATTACKS[sq as usize] & kings;

        ret & occ
    }

    fn least_valuable_seer2(
        board: &Board,
        occ: Bitboard,
        pot: Bitboard,
        player: Player,
    ) -> Option<(Piece, Bitboard)> {
        use Piece::*;
        use Player::*;
        let bbs = match player {
            White => board.white,
            Black => board.black,
        };

        const ORDER: [Piece; 6] = [Pawn, Knight, Bishop, Rook, Queen, King];

        for (&pc, &bb) in ORDER.iter().zip(bbs.iter()) {
            let and = bb & occ & pot;
            if and.into() {
                return Some((pc, and.last()));
            }
        }

        None
    }

    pub fn see_threshold(
        board: &Board,
        wb_pins: (Bitboard, Bitboard),
        init: Move,
        thres: i32,
    ) -> bool {
        use Piece::*;
        use Player::*;
        const VALUES: [i32; 6] = [100, 300, 300, 500, 900, 0];
        let get = |w, p| match p {
            White => board.white[w as usize],
            Black => board.black[w as usize],
        };

        let to_sq = init.to_sq();
        let to_bb = Bitboard::from(to_sq);
        let mut occ = (board.white_combined | board.black_combined) & !Bitboard::from(init.to_sq());
        let from_bb = Bitboard::from(init.from_sq());
        let initattack_pc = if init.promotion() != NoPiece {
            init.promotion()
        } else {
            board.get_piece(from_bb)
        };
        let mut player = !board.player;

        let init_tar_pc = board.get_piece(Bitboard::from(init.to_sq()));
        let mut score = if init_tar_pc != Piece::NoPiece {
            VALUES[init_tar_pc as usize]
        } else {
            // we don't like en passant
            if board.enp_square.0 != 0
                && Square::from(board.enp_square) == to_sq
                && initattack_pc == Pawn
            {
                if board.player == White {
                    occ ^= Bitboard(board.enp_square.0 >> 8);
                } else {
                    occ ^= Bitboard(board.enp_square.0 << 8);
                }
                100
            } else {
                0
            }
        } - thres;
        if score < 0 {
            return false;
        }
        score = VALUES[initattack_pc as usize] - score;
        occ ^= from_bb;
        if score <= 0 {
            return true;
        }
        // let white_pin = Self::pin_idea(board, board.white_king.into(), Player::White);
        // let black_pin = Self::pin_idea(board, board.black_king.into(), Player::Black);
        let (white_pin, black_pin) = wb_pins;
        // if the pin is along the line from our square, then pinner must be the piece there, and we
        // can just nuke it with see anyway
        let no_pinned = !(white_pin | black_pin)
            | (white_pin & BETWEEN_SQUARES[board.white[5].bitscan_lsb() as usize][to_sq as usize])
            | (black_pin & BETWEEN_SQUARES[board.black[5].bitscan_lsb() as usize][to_sq as usize]);
        let mut attadef = Self::seers(board, to_sq, occ) & no_pinned;

        while let Some((pc, bb)) = Self::least_valuable_seer2(board, occ, attadef, player) {
            if pc == Pawn || pc == Bishop || pc == Queen {
                let rays = Self::hyperbola2(
                    [occ, occ],
                    [to_bb, to_bb],
                    [
                        HYPQUINMASKS[to_sq as usize].diagonal,
                        HYPQUINMASKS[to_sq as usize].anti_diagonal,
                    ],
                )
                .into_iter()
                .reduce(|a, b| a | b)
                .unwrap();
                attadef |= rays & (get(Bishop, player) | get(Queen, player));
            }
            if pc == Rook || pc == Queen {
                let (ropm, rs) = Self::pre_hyprank(occ, to_bb, HYPQUINMASKS[to_sq as usize].rank);
                let mut rays = Self::hyperbola2(
                    [occ, ropm.0],
                    [to_bb, ropm.1],
                    [HYPQUINMASKS[to_sq as usize].file, ropm.2],
                );
                rays[1] = Self::post_hyprank(rays[1], rs);
                let rays = rays.into_iter().reduce(|a, b| a | b).unwrap();
                attadef |= rays & (get(Rook, player) | get(Queen, player));
            }
            attadef &= occ;

            let val = VALUES[pc as usize];
            score = val - score + 1;
            occ ^= bb;
            attadef ^= bb;
            player = !player;
            // wtf am i even doing man
            // eprintln!("{}", occ);
            // eprintln!("{}", attadef);
            // dbg!(player);
            // eprintln!("{}, \n{}", pc, bb);
            // dbg!(score);
            if pc == King
                && (attadef
                    & match player {
                        White => board.white_combined,
                        Black => board.black_combined,
                        // White => board.black_combined,
                        // Black => board.white_combined,
                    })
                .into()
            {
                // eprintln!("{}", attadef);
                // dbg!(attadef);
                // dbg!(player);
                player = !player;
                break;
            }
            if score <= 0 {
                break;
            }
        }
        // #[cfg(test)]
        // dbg!(&gain);

        player != board.player
    }

    pub fn pin_idea(board: &Board, king_sq: Square, player: Player) -> Bitboard {
        /*
         * okay hear me out
         * we start from square, and superpiece the rays out
         * so occ := (all pieces)
         * and set p0 := sum (all sliding squares of (king_sq, occ))
         * then we do potpin := p0 & (our combined_bb)
         * and occ' := occ ^ potpin
         * then we compute p1 := (all sliding squares of (king_sq, occ'))
         * and pin := 0
         * and finally for sq in (bitscan p1) do
         *   pin |= (between (king_sq, sq)) & potpin
         * done
         * ofc the fuckers have to be filtered by (bishops | queens) and (rooks | queens)
         * */
        let opp = board.player == player;
        let (bishops, rooks, queens, combined) = match opp {
            true => (
                board.get_bishops::<true>(),
                board.get_rooks::<true>(),
                board.get_queens::<true>(),
                board.get_combineds::<false>(),
            ),
            false => (
                board.get_bishops::<false>(),
                board.get_rooks::<false>(),
                board.get_queens::<false>(),
                board.get_combineds::<true>(),
            ),
        };
        let king_bb = Bitboard::from(king_sq);
        let mut occ = board.get_all() & !king_bb;

        let diagmask = HYPQUINMASKS[king_sq as usize].diagonal;
        let antimask = HYPQUINMASKS[king_sq as usize].anti_diagonal;
        let rankmask = HYPQUINMASKS[king_sq as usize].rank;
        let filemask = HYPQUINMASKS[king_sq as usize].file;
        let (ropm, rs) = Self::pre_hyprank(occ, king_bb, rankmask);
        let mut p0 = Self::hyperbola4(
            [occ, occ, occ, ropm.0],
            [king_bb, king_bb, king_bb, ropm.1],
            [diagmask, antimask, filemask, ropm.2],
        );
        p0[3] = Self::post_hyprank(p0[3], rs);
        let p0 = p0.into_iter().reduce(|a, b| a | b).unwrap();

        let potpin = p0 & combined;
        occ ^= potpin;

        let (ropm, rs) = Self::pre_hyprank(occ, king_bb, rankmask);
        let mut p1 = Self::hyperbola4(
            [occ, occ, occ, ropm.0],
            [king_bb, king_bb, king_bb, ropm.1],
            [diagmask, antimask, filemask, ropm.2],
        );
        p1[3] = Self::post_hyprank(p1[3], rs);
        let p1ad = (p1[0] | p1[1]) & (bishops | queens);
        let p1rf = (p1[2] | p1[3]) & (rooks | queens);

        let mut pinned = Bitboard(0);
        for pin in p1ad | p1rf {
            pinned |= BETWEEN_SQUARES[king_sq as usize][pin.bitscan_lsb() as usize] & potpin;
        }

        pinned
    }

    pub fn generate_moves<T: MoveList>(&self, board: &Board, move_list: &mut T) {
        self.pawn_moves::<T, false>(board, move_list);
        self.rook_moves::<T, false>(board, move_list, Bitboard::full());
        self.knight_moves::<T, false>(board, move_list, Bitboard::full());
        self.king_moves::<T, false>(board, move_list, Bitboard::full());
        self.queen_moves::<T, false>(board, move_list, Bitboard::full());
        self.bishop_moves::<T, false>(board, move_list, Bitboard::full());
        self.castle_moves::<T, false>(board, move_list);
        // self.genereate_captures(board, move_list);
        // self.genereate_quiets(board, move_list);
    }
    pub fn get_attacks<const OPPONENT: bool>(&self, board: &Board) -> Bitboard {
        let mut ret = Bitboard(0);
        ret |= Self::rook_attacks::<OPPONENT>(&self, board);
        ret |= Self::bishop_attacks::<OPPONENT>(&self, board);
        ret |= Self::king_attacks::<OPPONENT>(&self, board);
        ret |= Self::queen_attacks::<OPPONENT>(&self, board);
        ret |= Self::knight_attacks::<OPPONENT>(&self, board);
        ret |= Self::pawn_attacks::<OPPONENT>(&self, board);
        ret
    }
    pub fn new(board: &Board) -> Self {
        let mut movegen = Self {
            pinned: Bitboard(0),
            file_pin: Bitboard(0),
            threatened: Bitboard(0),
            rank_pin: Bitboard(0),
            diag_pin: Bitboard(0),
            anti_pin: Bitboard(0),
            checkcnt: 0,
            checkers: Bitboard(0),
            checkslide: Bitboard(0),
        };
        movegen.gen_king_pinned_checked_threatened(board);
        movegen.gen_king_check_threatened_nonslide(board);
        movegen
    }

    pub fn in_checkp(&self) -> bool {
        self.checkcnt > 0
    }

    /// generate the various attacks from the king's position, and if it overlaps a corresponding
    /// piece on opponents side, then they can see us too.
    pub fn in_check(board: &Board) -> bool {
        let king = board.get_kings::<false>();
        let king_pos = king.bitscan_lsb() as usize;
        if king_pos == 64 {
            eprintln!("{}", board);
        }

        // pawns
        let opp_pawn = board.get_pawns::<true>();
        let pawn_att = match board.player {
            Player::White => &WHITE_PAWN_ATTACKS,
            Player::Black => &BLACK_PAWN_ATTACKS,
        };
        if (pawn_att[king_pos] & opp_pawn).into() {
            return true;
        }

        // knights
        let opp_knight = board.get_knights::<true>();
        if (KNIGHT_ATTACKS[king_pos] & opp_knight).into() {
            return true;
        }

        let all = board.get_all();
        // rank/file slider
        let opp_rook_queen = board.get_rooks::<true>() | board.get_queens::<true>();
        let rank = Self::hyperbola_quintessence_rank(all, king, HYPQUINMASKS[king_pos].rank);
        if (rank & opp_rook_queen).into() {
            return true;
        }
        let file = Self::hyperbola_quintessence(all, king, HYPQUINMASKS[king_pos].file);
        if (file & opp_rook_queen).into() {
            return true;
        }

        // diag/anti slider
        let opp_bishop_queen = board.get_bishops::<true>() | board.get_queens::<true>();
        let diag = Self::hyperbola_quintessence(all, king, HYPQUINMASKS[king_pos].diagonal);
        if (diag & opp_bishop_queen).into() {
            return true;
        }
        let anti = Self::hyperbola_quintessence(all, king, HYPQUINMASKS[king_pos].anti_diagonal);
        if (anti & opp_bishop_queen).into() {
            return true;
        }

        false
    }

    pub fn generate_captures<T: MoveList>(&self, board: &Board, move_list: &mut T) {
        let mask = board.get_combineds::<true>();
        self.pawn_captures::<T, false>(board, move_list);
        self.rook_moves::<T, false>(board, move_list, mask);
        self.knight_moves::<T, false>(board, move_list, mask);
        self.king_moves::<T, false>(board, move_list, mask);
        self.queen_moves::<T, false>(board, move_list, mask);
        self.bishop_moves::<T, false>(board, move_list, mask);
        // technically not capture, but is noisy so whatever
        self.promotions::<T, false>(board, move_list);
    }
    pub fn generate_quiets<T: MoveList>(&self, board: &Board, move_list: &mut T) {
        let mask = (!board.get_combineds::<true>()) & Bitboard::full();
        self.pawn_quiets::<T, false>(board, move_list);
        self.rook_moves::<T, false>(board, move_list, mask);
        self.knight_moves::<T, false>(board, move_list, mask);
        self.king_moves::<T, false>(board, move_list, mask);
        self.queen_moves::<T, false>(board, move_list, mask);
        self.bishop_moves::<T, false>(board, move_list, mask);
        self.castle_moves::<T, false>(board, move_list);
    }

    pub fn count_moves(&self, board: &Board) -> u64 {
        let move_list = &mut DefaultMoveList::new();
        let mask = Bitboard::full();
        let mut count = 0;
        count += self.pawn_moves::<_, true>(board, move_list);
        count += self.rook_moves::<_, true>(board, move_list, mask);
        count += self.knight_moves::<_, true>(board, move_list, mask);
        count += self.king_moves::<_, true>(board, move_list, mask);
        count += self.queen_moves::<_, true>(board, move_list, mask);
        count += self.bishop_moves::<_, true>(board, move_list, mask);
        count += self.castle_moves::<_, true>(board, move_list);
        count
    }
}
