//! A lock-free latest-value slot: one thread writes a small value, others
//! read the most recent complete one. No locks, no allocation, no unsafe.
//!
//! The value is stored as `N` 32-bit words behind a sequence counter (a
//! seqlock over atomics). The writer never waits. A reader retries only
//! while a write is in the middle of its few stores.

use std::marker::PhantomData;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};

/// A value that packs into `N` 32-bit words.
pub trait Words<const N: usize>: Copy {
    fn to_words(&self) -> [u32; N];
    fn from_words(words: &[u32; N]) -> Self;
}

/// The latest value of a `T`. One writer at a time (two writers would not
/// corrupt memory, but could publish a mix of both values).
pub struct Latest<T, const N: usize> {
    seq: AtomicU32,
    words: [AtomicU32; N],
    kind: PhantomData<fn() -> T>,
}

impl<T: Words<N>, const N: usize> Latest<T, N> {
    pub fn new(value: T) -> Self {
        let w = value.to_words();
        Latest { seq: AtomicU32::new(0), words: std::array::from_fn(|i| AtomicU32::new(w[i])), kind: PhantomData }
    }

    /// Publishes a value. Never waits.
    pub fn write(&self, value: T) {
        let w = value.to_words();
        // Odd while the words are being replaced.
        self.seq.fetch_add(1, SeqCst);
        for (slot, word) in self.words.iter().zip(w) {
            slot.store(word, SeqCst);
        }
        self.seq.fetch_add(1, SeqCst);
    }

    /// The most recent complete value.
    pub fn read(&self) -> T {
        loop {
            let before = self.seq.load(SeqCst);
            if before & 1 == 0 {
                let w: [u32; N] = std::array::from_fn(|i| self.words[i].load(SeqCst));
                if self.seq.load(SeqCst) == before {
                    return T::from_words(&w);
                }
            }
            std::hint::spin_loop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    #[derive(Clone, Copy, PartialEq, Debug)]
    struct Four([u32; 4]);
    impl Words<4> for Four {
        fn to_words(&self) -> [u32; 4] {
            self.0
        }
        fn from_words(w: &[u32; 4]) -> Self {
            Four(*w)
        }
    }

    #[test]
    fn reads_what_was_written() {
        let s = Latest::new(Four([1, 2, 3, 4]));
        assert_eq!(s.read(), Four([1, 2, 3, 4]));
        s.write(Four([9; 4]));
        assert_eq!(s.read(), Four([9; 4]));
    }

    #[test]
    fn a_reader_never_sees_half_a_write() {
        let s = Arc::new(Latest::new(Four([0; 4])));
        let stop = Arc::new(AtomicBool::new(false));
        let writer = {
            let (s, stop) = (s.clone(), stop.clone());
            std::thread::spawn(move || {
                let mut n = 0u32;
                while !stop.load(SeqCst) {
                    n = n.wrapping_add(1);
                    s.write(Four([n; 4]));
                }
            })
        };
        for _ in 0..200_000 {
            let Four(w) = s.read();
            assert!(w.iter().all(|&x| x == w[0]), "torn read {w:?}");
        }
        stop.store(true, SeqCst);
        writer.join().unwrap();
    }
}
