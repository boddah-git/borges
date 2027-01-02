use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use crate::{error::ReadError, interface::Observer, model::Record};

struct State {
    records: VecDeque<Record>,
    /// How many records came before the oldest one kept.
    dropped: u64,
    capacity: usize,
    closed: bool,
}

impl State {
    fn end(&self) -> u64 {
        self.dropped + self.records.len() as u64
    }
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    // Nothing can panic halfway through an update, so poisoned data is sound.
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The bus's side of the history. Dropping it closes the observers.
pub(super) struct History(Arc<Mutex<State>>);

impl History {
    pub(super) fn new(capacity: usize) -> Self {
        Self(Arc::new(Mutex::new(State {
            records: VecDeque::new(),
            dropped: 0,
            capacity,
            closed: false,
        })))
    }

    pub(super) fn set_capacity(&mut self, capacity: usize) {
        let mut state = lock(&self.0);
        state.capacity = capacity;
        while state.records.len() > capacity {
            state.records.pop_front();
            state.dropped += 1;
        }
    }

    /// Whether any observer is still around.
    pub(super) fn observed(&self) -> bool {
        Arc::strong_count(&self.0) > 1
    }

    pub(super) fn push(&mut self, record: &Record) {
        // With no observers there is nobody to keep records for.
        let observed = self.observed();
        let mut state = lock(&self.0);
        if !observed {
            state.dropped = state.end();
            state.records.clear();
            return;
        }
        state.records.push_back(record.clone());
        if state.records.len() > state.capacity {
            state.records.pop_front();
            state.dropped += 1;
        }
    }

    pub(super) fn observer(&self) -> BusObserver {
        BusObserver {
            cursor: lock(&self.0).end(),
            state: Arc::clone(&self.0),
        }
    }
}

impl Drop for History {
    fn drop(&mut self) {
        lock(&self.0).closed = true;
    }
}

/// Reads what a [`Bus`](super::Bus) has dispatched. It can move to another
/// thread.
pub struct BusObserver {
    state: Arc<Mutex<State>>,
    /// The position of the next record to read.
    cursor: u64,
}

impl Observer for BusObserver {
    fn try_read(&mut self) -> Result<Vec<Record>, ReadError> {
        let state = lock(&self.state);
        if self.cursor < state.dropped {
            let missed = state.dropped - self.cursor;
            self.cursor = state.dropped;
            return Err(ReadError::Gap { missed });
        }
        // The difference is at most the number of records kept.
        let unread = (self.cursor - state.dropped) as usize;
        let batch: Vec<Record> = state.records.range(unread..).cloned().collect();
        if batch.is_empty() && state.closed {
            return Err(ReadError::Closed);
        }
        self.cursor = state.end();
        Ok(batch)
    }
}
