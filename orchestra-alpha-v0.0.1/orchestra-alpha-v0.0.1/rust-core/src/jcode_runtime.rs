// SPDX-License-Identifier: Apache-2.0
// Portions adapted from 1jehuang/jcode (commit 3cfcccca63, MIT License),
// crates/jcode-agent-runtime/src/lib.rs.
//! Phase C — Cooperative Soft-Interrupt & Epoch-Safe Cancellation Runtime.
//!
//! Provides zero-dependency std Rust primitives for request-scoped cancellation,
//! epoch-safe reset (preventing racing cancel erasure), late-result rejection,
//! and typed soft-interrupt message queues across Council, Singularity, and JARVIS.

#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoftInterruptSource {
    JarvisUser,
    User,
    System,
    BackgroundTask,
    FileActivity,
}

#[derive(Debug, Clone)]
pub struct SoftInterruptMessage {
    pub content: String,
    pub urgent: bool,
    pub source: SoftInterruptSource,
    pub client_id: Option<String>,
}

pub type SoftInterruptQueue = Arc<Mutex<Vec<SoftInterruptMessage>>>;

pub fn new_soft_interrupt_queue() -> SoftInterruptQueue {
    Arc::new(Mutex::new(Vec::new()))
}

pub fn enqueue_soft_interrupt(queue: &SoftInterruptQueue, msg: SoftInterruptMessage) {
    let mut g = queue.lock().unwrap_or_else(|e| e.into_inner());
    g.push(msg);
}

pub fn drain_soft_interrupts(queue: &SoftInterruptQueue) -> Vec<SoftInterruptMessage> {
    let mut g = queue.lock().unwrap_or_else(|e| e.into_inner());
    std::mem::take(&mut *g)
}

pub fn cancel_queued_interrupt(queue: &SoftInterruptQueue, client_id: &str) -> bool {
    let mut g = queue.lock().unwrap_or_else(|e| e.into_inner());
    let before = g.len();
    g.retain(|m| m.client_id.as_deref() != Some(client_id));
    g.len() < before
}

/// Epoch-safe interrupt signal adapted from `1jehuang/jcode` (`3cfcccca63`, MIT).
/// Combines `AtomicBool` (lock-free read) with monotonic `epoch` and `Condvar` wake
/// so a racing `fire()` is never silently erased by a stale `reset_if_epoch()`.
#[derive(Clone)]
pub struct InterruptSignal {
    flag: Arc<AtomicBool>,
    epoch: Arc<AtomicU64>,
    wake: Arc<(Mutex<()>, Condvar)>,
}

impl InterruptSignal {
    pub fn new() -> Self {
        Self {
            flag: Arc::new(AtomicBool::new(false)),
            epoch: Arc::new(AtomicU64::new(0)),
            wake: Arc::new((Mutex::new(()), Condvar::new())),
        }
    }

    pub fn fire(&self) {
        self.epoch.fetch_add(1, Ordering::SeqCst);
        self.flag.store(true, Ordering::SeqCst);
        let _guard = self.wake.0.lock().unwrap_or_else(|e| e.into_inner());
        self.wake.1.notify_all();
    }

    pub fn is_set(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    pub fn epoch(&self) -> u64 {
        self.epoch.load(Ordering::SeqCst)
    }

    /// Reset only if no newer `fire()` occurred since `expected_epoch`.
    pub fn reset_if_epoch(&self, expected_epoch: u64) -> bool {
        if self.epoch.load(Ordering::SeqCst) != expected_epoch {
            return false;
        }
        self.flag.store(false, Ordering::SeqCst);
        if self.epoch.load(Ordering::SeqCst) != expected_epoch {
            self.flag.store(true, Ordering::SeqCst);
            let _guard = self.wake.0.lock().unwrap_or_else(|e| e.into_inner());
            self.wake.1.notify_all();
            return false;
        }
        true
    }

    pub fn wait_timeout(&self, dur: Duration) -> bool {
        if self.is_set() {
            return true;
        }
        let guard = self.wake.0.lock().unwrap_or_else(|e| e.into_inner());
        let (_g, _) = self
            .wake
            .1
            .wait_timeout_while(guard, dur, |_| !self.is_set())
            .unwrap_or_else(|e| e.into_inner());
        self.is_set()
    }

    pub fn as_atomic(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.flag)
    }

    pub fn same_instance(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.flag, &other.flag)
    }
}

impl Default for InterruptSignal {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jcode_interrupt_signal_preserves_epoch_and_rejects_stale_reset() {
        let sig = InterruptSignal::new();
        let clone = sig.clone();
        assert!(sig.same_instance(&clone));
        assert!(!sig.is_set());

        sig.fire();
        let ep1 = sig.epoch();
        assert!(clone.is_set());
        assert_eq!(ep1, 1);

        // Newer fire invalidates stale epoch reset
        clone.fire();
        assert!(!sig.reset_if_epoch(ep1));
        assert!(sig.is_set());

        // Matching latest epoch succeeds
        let ep2 = sig.epoch();
        assert!(sig.reset_if_epoch(ep2));
        assert!(!sig.is_set());
    }

    #[test]
    fn jcode_soft_interrupt_queue_supports_client_id_cancellation() {
        let q = new_soft_interrupt_queue();
        enqueue_soft_interrupt(
            &q,
            SoftInterruptMessage {
                content: "switch model".into(),
                urgent: true,
                source: SoftInterruptSource::JarvisUser,
                client_id: Some("req-1".into()),
            },
        );
        enqueue_soft_interrupt(
            &q,
            SoftInterruptMessage {
                content: "file edited".into(),
                urgent: false,
                source: SoftInterruptSource::FileActivity,
                client_id: Some("req-2".into()),
            },
        );
        assert!(cancel_queued_interrupt(&q, "req-1"));
        assert!(!cancel_queued_interrupt(&q, "req-1"));
        let items = drain_soft_interrupts(&q);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].source, SoftInterruptSource::FileActivity);
    }
}
