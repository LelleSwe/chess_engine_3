use crate::{arrayvec::ArrayVec, zobrist::Zobrist};

pub struct SizedMap<const N: usize> {
    inner: ArrayVec<(Zobrist, u32), N>,
    len: usize,
}

impl<const N: usize> SizedMap<N> {
    pub fn new() -> Self {
        let mut ret = Self {
            inner: ArrayVec::new(),
            len: 0,
        };
        for _ in 0..N {
            ret.inner.push((Zobrist(0), 0));
        }
        ret
    }

    pub fn increment(&mut self, hash: Zobrist) {
        let mut idx = hash.0 as usize % N;
        loop {
            let r = self.inner.get_borrow_mut(idx);
            if r.0 == Zobrist(0) {
                r.0 = hash;
                r.1 = 1;
                self.len += 1;
                break;
            }
            if r.0 == hash {
                r.1 += 1;
                break;
            }

            idx = (idx + 1) % N;
        }
    }

    pub fn decrement(&mut self, hash: Zobrist) {
        let mut idx = hash.0 as usize % N;
        loop {
            let r = self.inner.get_borrow_mut(idx);
            if r.0 == Zobrist(0) {
                break;
            }
            if r.0 == hash {
                r.1 -= 1;
                if r.1 == 0 {
                    r.0 = Zobrist(0);
                    self.len -= 1;
                }
                break;
            }

            idx = (idx + 1) % N;
        }
    }

    pub fn is_3rep(&self, hash: Zobrist) -> bool {
        let mut idx = hash.0 as usize % N;
        loop {
            let r = self.inner.get_borrow(idx);
            if r.0 == Zobrist(0) {
                break;
            }
            if r.0 == hash {
                if r.1 == 3 {
                    return true;
                }
                break;
            }

            idx = (idx + 1) % N;
        }
        false
    }

    pub fn clear(&mut self) {
        for i in 0..N {
            *self.inner.get_borrow_mut(i) = (Zobrist(0), 0);
        }
        self.len = 0;
    }

    pub fn len(&self) -> usize {
        self.len
    }
}
