use core::cmp::PartialEq;
use core::fmt::{Display, Write};
use core::iter::{self, Iterator};
use core::ops::{FnMut, Index, IndexMut};
use std::cmp::Ordering;
use std::fmt::Debug;
use std::mem::MaybeUninit;
// use std::ptr;

#[derive(Debug)]
pub struct ArrayVec<T, const N: usize> {
    data: [T; N],
    size: usize,
}

impl<T: Copy + Clone, const N: usize> ArrayVec<T, N> {
    pub fn new() -> Self {
        ArrayVec {
            data: unsafe { MaybeUninit::uninit().assume_init() },
            size: 0,
        }
    }

    pub fn push(&mut self, elem: T) {
        if self.size >= N {
            panic!("Tried to push to full ArrayVec!");
        }
        self.data[self.size] = elem;
        self.size += 1;
    }

    pub fn pop(&mut self) -> T {
        if self.size == 0 {
            panic!("Tried to pop from empty ArrayVec!");
        }

        let elem = self.data[self.size - 1];
        self.size -= 1;
        // unsafe { ptr::read(elem) }
        elem
    }

    pub fn get(&self, idx: usize) -> T {
        if idx >= self.size {
            panic!("Tried to get at illegal index {} in ArrayVec!", idx);
        }

        self.data[idx]
        // unsafe { ptr::read(elem) }
    }

    pub fn get_borrow<'a>(&'a self, idx: usize) -> &'a T {
        if idx >= self.size {
            panic!("Tried to get at illegal index {} in ArrayVec!", idx);
        }

        let elem = &self.data[idx];
        elem
    }
    pub fn get_borrow_mut<'a>(&'a mut self, idx: usize) -> &'a mut T {
        if idx >= self.size {
            panic!("Tried to get at illegal index {} in ArrayVec!", idx);
        }

        let elem = &mut self.data[idx];
        elem
    }

    pub fn last(&self) -> T {
        if self.size == 0 {
            panic!("Tried to get last from empty ArrayVec!");
        }

        // let elem = &self.data[self.size - 1] as *const T;
        // unsafe { ptr::read(elem) }
        self.data[self.size - 1]
    }

    pub fn drop(&mut self) {
        if self.size == 0 {
            panic!("Tried to get last from empty ArrayVec!");
        }

        self.size -= 1;
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn clear(&mut self) {
        self.size = 0;
    }

    pub fn iter(&self) -> ArrayVecIter<'_, T, N> {
        ArrayVecIter {
            arr: &self,
            index: 0,
        }
    }

    pub fn into_iter(self) -> impl Iterator<Item = T> {
        let mut idx = 0;
        iter::from_fn(move || {
            if idx >= self.size() {
                None
            } else {
                let ret = self.get(idx);
                idx += 1;
                Some(ret)
            }
        })
    }

    pub fn sort_unstable_by<F>(&mut self, cmp: F)
    where
        F: FnMut(&T, &T) -> Ordering,
    {
        self.data[..self.size].sort_unstable_by(cmp);
    }

    pub fn sort_unstable_by_key<K, F>(&mut self, cmp: F)
    where
        F: FnMut(&T) -> K,
        K: Ord,
    {
        self.data[..self.size].sort_unstable_by_key(cmp);
    }

    // didn't think I'd need this, but what do you know
    pub fn sort_by_key<K, F>(&mut self, cmp: F)
    where
        F: FnMut(&T) -> K,
        K: Ord,
    {
        self.data[..self.size].sort_by_key(cmp);
    }

    pub fn partition_point<F>(&self, cmp: F) -> usize
    where
        F: Fn(&T) -> bool,
    {
        self.data.partition_point(cmp)
    }
}

impl<T: Ord, const N: usize> ArrayVec<T, N> {
    pub fn sort_unstable(&mut self) {
        self.data[..self.size].sort_unstable();
    }
}

impl<T: Copy + Clone + PartialEq, const N: usize> ArrayVec<T, N> {
    pub fn contains(&self, elem: &T) -> bool {
        self.iter().any(|e| e == elem)
    }
}

impl<T: PartialEq, const N: usize> PartialEq for ArrayVec<T, N> {
    fn eq(&self, other: &Self) -> bool {
        if self.size != other.size {
            return false;
        }

        for i in 0..self.size {
            if self.data[i] != other.data[i] {
                return false;
            }
        }
        true
    }
}

impl<T: PartialOrd, const N: usize> PartialOrd for ArrayVec<T, N> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        // sizes
        if self.size > other.size {
            return Some(Ordering::Greater);
        }
        if self.size < other.size {
            return Some(Ordering::Less);
        }

        for i in 0..self.size {
            if self.data[i] < other.data[i] {
                return Some(Ordering::Less);
            }
            if self.data[i] > other.data[i] {
                return Some(Ordering::Greater);
            }
        }
        Some(Ordering::Equal)
    }
}

impl<T: PartialEq + Copy + Clone, const N: usize> Eq for ArrayVec<T, N> {}
impl<T: PartialOrd + Copy + Clone, const N: usize> Ord for ArrayVec<T, N> {
    fn cmp(&self, other: &Self) -> Ordering {
        // sizes
        if self.size > other.size {
            return Ordering::Greater;
        }
        if self.size < other.size {
            return Ordering::Less;
        }

        for i in 0..self.size {
            if self.data[i] < other.data[i] {
                return Ordering::Less;
            }
            if self.data[i] > other.data[i] {
                return Ordering::Greater;
            }
        }
        Ordering::Equal
    }
}

pub struct ArrayVecIter<'a, T: Copy + Clone, const N: usize> {
    arr: &'a ArrayVec<T, N>,
    index: usize,
}

impl<'a, T: Copy + Clone, const N: usize> Iterator for ArrayVecIter<'a, T, N> {
    type Item = &'a T;
    fn next(&mut self) -> Option<Self::Item> {
        if self.index >= self.arr.size() {
            return None;
        }

        let ret = self.arr.get_borrow(self.index);
        self.index += 1;
        Some(ret)
    }
}

impl<T: Copy + Clone, const N: usize> Index<usize> for ArrayVec<T, N> {
    type Output = T;
    fn index(&self, index: usize) -> &Self::Output {
        self.get_borrow(index)
    }
}
impl<T: Copy + Clone, const N: usize> IndexMut<usize> for ArrayVec<T, N> {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        self.get_borrow_mut(index)
    }
}

// impl<T: Display, const N: usize> Display for ArrayVec<T, N> {
//     fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
//         for i in 0..self.size() {
//             if i == self.size() - 1 {
//                 self[i].fmt(f)?;
//             } else {
//                 self[i].fmt(f)?;
//                 f.write_str(", ")?;
//             }
//         }
//         Ok(())
//     }
// }

// well and truly impressive thinking going on here
impl<T: Display + Copy + Clone, K: Display + Copy + Clone, const N: usize> Display
    for ArrayVec<(T, K), N>
{
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        for i in 0..self.size() {
            if i == self.size() - 1 {
                f.write_char('(')?;
                Display::fmt(&self[i].0, f)?;
                f.write_str(", ")?;
                Display::fmt(&self[i].1, f)?;
                f.write_char(')')?;
            } else {
                f.write_char('(')?;
                Display::fmt(&self[i].0, f)?;
                f.write_str(", ")?;
                Display::fmt(&self[i].1, f)?;
                f.write_str(") ")?;
            }
        }
        Ok(())
    }
}
