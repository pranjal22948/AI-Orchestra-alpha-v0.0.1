// SPDX-License-Identifier: Apache-2.0
//! Generation V (Section 23): Authoritative 16-State Task Lifecycle State Machine.
//!
//! Enforces explicit legal transitions and persists structured transition traces
//! for crash-safe checkpoint recovery.
#![allow(dead_code)]

use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskState {
    Received,
    Validated,
    Classified,
    Planned,
    WaitingForResources,
    ModelLoading,
    Ready,
    Executing,
    Verifying,
    Correcting,
    Escalating,
    Completed,
    Partial,
    Paused,
    Failed,
    Cancelled,
}

impl TaskState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Received => "RECEIVED",
            Self::Validated => "VALIDATED",
            Self::Classified => "CLASSIFIED",
            Self::Planned => "PLANNED",
            Self::WaitingForResources => "WAITING_FOR_RESOURCES",
            Self::ModelLoading => "MODEL_LOADING",
            Self::Ready => "READY",
            Self::Executing => "EXECUTING",
            Self::Verifying => "VERIFYING",
            Self::Correcting => "CORRECTING",
            Self::Escalating => "ESCALATING",
            Self::Completed => "COMPLETED",
            Self::Partial => "PARTIAL",
            Self::Paused => "PAUSED",
            Self::Failed => "FAILED",
            Self::Cancelled => "CANCELLED",
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        if self.is_terminal() {
            return false;
        }
        if next == Self::Cancelled || next == Self::Failed || next == Self::Paused {
            return true;
        }
        match self {
            Self::Received => next == Self::Validated,
            Self::Validated => next == Self::Classified,
            Self::Classified => next == Self::Planned || next == Self::Completed,
            Self::Planned => {
                matches!(
                    next,
                    Self::WaitingForResources | Self::ModelLoading | Self::Ready
                )
            }
            Self::WaitingForResources => {
                matches!(next, Self::ModelLoading | Self::Ready)
            }
            Self::ModelLoading => next == Self::Ready,
            Self::Ready => next == Self::Executing,
            Self::Executing => matches!(next, Self::Verifying | Self::Partial),
            Self::Verifying => {
                matches!(
                    next,
                    Self::Completed | Self::Correcting | Self::Escalating | Self::Partial
                )
            }
            Self::Correcting => {
                matches!(next, Self::Verifying | Self::Escalating | Self::Partial)
            }
            Self::Escalating => {
                matches!(next, Self::Planned | Self::ModelLoading | Self::Executing)
            }
            Self::Partial | Self::Paused => matches!(
                next,
                Self::WaitingForResources | Self::Ready | Self::Planned
            ),
            Self::Completed | Self::Failed | Self::Cancelled => false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TaskLifecycle {
    pub task_id: String,
    pub current: TaskState,
    pub history: Vec<(String, String, String)>,
}

impl TaskLifecycle {
    pub fn new(task_id: impl Into<String>) -> Self {
        Self {
            task_id: task_id.into(),
            current: TaskState::Received,
            history: Vec::new(),
        }
    }

    pub fn transition(&mut self, next: TaskState, reason: &str) -> Result<(), String> {
        if !self.current.can_transition_to(next) {
            return Err(format!(
                "illegal state transition {} -> {} (reason: {reason})",
                self.current.as_str(),
                next.as_str()
            ));
        }
        self.history.push((
            self.current.as_str().to_string(),
            next.as_str().to_string(),
            reason.to_string(),
        ));
        self.current = next;
        Ok(())
    }

    pub fn to_json(&self) -> Value {
        json!({
            "task_id": self.task_id,
            "current_state": self.current.as_str(),
            "terminal": self.current.is_terminal(),
            "transitions": self.history.iter().map(|(from, to, why)| {
                json!({"from": from, "to": to, "reason": why})
            }).collect::<Vec<_>>()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legal_lifecycle_reaches_completed_and_blocks_post_terminal_changes() {
        let mut lc = TaskLifecycle::new("T-001");
        lc.transition(TaskState::Validated, "schema ok").unwrap();
        lc.transition(TaskState::Classified, "moderate").unwrap();
        lc.transition(TaskState::Planned, "1 specialist").unwrap();
        lc.transition(TaskState::Ready, "budget admitted").unwrap();
        lc.transition(TaskState::Executing, "inference started")
            .unwrap();
        lc.transition(TaskState::Verifying, "independent validator")
            .unwrap();
        lc.transition(TaskState::Correcting, "fixed json").unwrap();
        lc.transition(TaskState::Verifying, "re-verified").unwrap();
        lc.transition(TaskState::Completed, "verified pass")
            .unwrap();
        assert!(lc.current.is_terminal());
        assert!(lc.transition(TaskState::Executing, "illegal").is_err());
    }

    #[test]
    fn illegal_skip_from_received_to_completed_is_rejected() {
        let mut lc = TaskLifecycle::new("T-BAD");
        assert!(lc.transition(TaskState::Completed, "skip").is_err());
        assert_eq!(lc.current, TaskState::Received);
    }
}
