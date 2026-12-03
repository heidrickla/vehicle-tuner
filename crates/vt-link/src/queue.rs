//! A queue between two threads, bounded by bytes. A push that would pass the bound is refused
//! and counted, so memory stays fixed when the consumer falls behind and the count says what
//! was lost.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// What a queue refused since its count was last taken.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Dropped {
    pub items: u64,
    pub bytes: u64,
}

impl Dropped {
    pub fn any(&self) -> bool {
        self.items > 0
    }
}

pub struct Bounded<T> {
    limit: usize,
    state: Mutex<State<T>>,
    ready: Condvar,
}

struct State<T> {
    items: VecDeque<(T, usize)>,
    bytes: usize,
    peak: usize,
    dropped: Dropped,
}

impl<T> Bounded<T> {
    pub fn new(limit_bytes: usize) -> Bounded<T> {
        Bounded {
            limit: limit_bytes,
            state: Mutex::new(State {
                items: VecDeque::new(),
                bytes: 0,
                peak: 0,
                dropped: Dropped::default(),
            }),
            ready: Condvar::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State<T>> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Queues `item`, which costs `bytes` against the bound; false when it would pass the
    /// bound, and then it is dropped and counted.
    pub fn push(&self, item: T, bytes: usize) -> bool {
        let mut s = self.lock();
        if s.bytes + bytes > self.limit {
            s.dropped.items += 1;
            s.dropped.bytes += bytes as u64;
            return false;
        }
        s.items.push_back((item, bytes));
        s.bytes += bytes;
        s.peak = s.peak.max(s.bytes);
        self.ready.notify_one();
        true
    }

    /// Queues the item that ends a stream (a close or an error) whatever the bound: losing it
    /// would leave the consumer waiting on a stream that is gone. It costs nothing.
    pub fn push_last(&self, item: T) {
        self.lock().items.push_back((item, 0));
        self.ready.notify_one();
    }

    /// The oldest item, waiting up to `timeout` for one.
    pub fn pop(&self, timeout: Duration) -> Option<T> {
        let deadline = Instant::now() + timeout;
        let mut s = self.lock();
        loop {
            if let Some((item, bytes)) = s.items.pop_front() {
                s.bytes -= bytes;
                return Some(item);
            }
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            s = match self.ready.wait_timeout(s, deadline - now) {
                Ok((g, _)) => g,
                Err(p) => p.into_inner().0,
            };
        }
    }

    pub fn try_pop(&self) -> Option<T> {
        self.pop(Duration::ZERO)
    }

    /// What was refused since the last call, and resets the count.
    pub fn take_dropped(&self) -> Dropped {
        std::mem::take(&mut self.lock().dropped)
    }

    /// The most bytes it has held at once.
    pub fn peak_bytes(&self) -> usize {
        self.lock().peak
    }

    pub fn limit_bytes(&self) -> usize {
        self.limit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn pushes_past_the_bound_are_refused_and_counted() {
        let q = Bounded::new(10);
        assert!(q.push("a", 4));
        assert!(q.push("b", 6));
        assert!(!q.push("c", 1));
        assert!(!q.push("d", 3));
        assert_eq!(q.take_dropped(), Dropped { items: 2, bytes: 4 });
        assert_eq!(q.take_dropped(), Dropped::default());
        assert_eq!(q.try_pop(), Some("a"));
        assert!(q.push("e", 4), "room comes back as items are taken");
        assert_eq!(q.peak_bytes(), 10);
        q.push_last("end");
        assert_eq!(
            [q.try_pop(), q.try_pop(), q.try_pop(), q.try_pop()],
            [Some("b"), Some("e"), Some("end"), None]
        );
    }

    #[test]
    fn a_slow_consumer_never_lets_it_pass_its_bound() {
        let q = Arc::new(Bounded::new(1000));
        let producer = {
            let q = q.clone();
            thread::spawn(move || (0..10_000).filter(|i| q.push(*i, 37)).count())
        };
        let mut got = 0;
        loop {
            match q.pop(Duration::from_millis(5)) {
                Some(_) => {
                    got += 1;
                    thread::sleep(Duration::from_micros(50));
                }
                None if producer.is_finished() => break,
                None => {}
            }
        }
        let kept = producer.join().unwrap();
        let dropped = q.take_dropped();
        assert_eq!(kept, got);
        assert_eq!(kept as u64 + dropped.items, 10_000);
        assert!(dropped.items > 0);
        assert!(q.peak_bytes() <= 1000, "{}", q.peak_bytes());
    }

    #[test]
    fn pop_waits_for_an_item_or_its_timeout() {
        let q = Arc::new(Bounded::new(10));
        assert_eq!(q.pop(Duration::from_millis(20)), None::<u8>);
        let p = q.clone();
        let t = thread::spawn(move || {
            thread::sleep(Duration::from_millis(20));
            p.push(7u8, 1);
        });
        assert_eq!(q.pop(Duration::from_secs(5)), Some(7));
        t.join().unwrap();
    }
}
