//! Reading many files at once.

use std::sync::atomic::{AtomicUsize, Ordering};

/// Threads for background reading: all but one, which is left for the window.
pub fn background_threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1).max(1))
}

/// `f` of every item, in the items' order, on up to `threads` threads.
pub fn map<T: Sync, R: Send>(threads: usize, items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    // Each thread takes the next item until none is left: files differ in size.
    let work = || {
        let mut done = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(i) else {
                return done;
            };
            done.push((i, f(item)));
        }
    };
    let mut all: Vec<(usize, R)> = std::thread::scope(|s| {
        let helpers: Vec<_> = (1..threads.min(items.len()))
            .map(|_| s.spawn(work))
            .collect();
        let mut all = work();
        for h in helpers {
            match h.join() {
                Ok(done) => all.extend(done),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
        all
    });
    all.sort_by_key(|(i, _)| *i);
    all.into_iter().map(|(_, r)| r).collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use std::sync::{Barrier, Mutex};

    #[test]
    fn results_keep_the_items_order() {
        let items: Vec<u32> = (0..500).collect();
        for threads in [0, 1, 4, 1000] {
            let out = map(threads, &items, |n| n * 2);
            assert_eq!(out, items.iter().map(|n| n * 2).collect::<Vec<_>>());
        }
        assert!(map(4, &[] as &[u32], |n| *n).is_empty());
    }

    #[test]
    fn items_really_run_at_the_same_time() {
        // Each waits for the other: on one thread this would never finish.
        let both = Barrier::new(2);
        let seen = Mutex::new(0);
        map(2, &[1, 2], |n| {
            both.wait();
            *seen.lock().unwrap() += n;
        });
        assert_eq!(*seen.lock().unwrap(), 3);
    }
}
