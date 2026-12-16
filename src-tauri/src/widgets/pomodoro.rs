use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

pub const DEFAULT_FOCUS_MINS: u32 = 25;
pub const DEFAULT_SHORT_BREAK_MINS: u32 = 5;
pub const DEFAULT_LONG_BREAK_MINS: u32 = 15;
pub const DEFAULT_SESSIONS_BEFORE_LONG: u32 = 4;
pub const DEFAULT_TASK_LABEL: &str = "Deep work";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PomodoroPhase {
    Focus,
    ShortBreak,
    LongBreak,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PomodoroStatus {
    Ready,
    Running,
    Paused,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PomodoroAction {
    Start,
    Pause,
    Toggle,
    Reset,
    Skip,
    SetPreset { minutes: u32 },
    SetTask { label: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PomodoroCompletion {
    pub completed: PomodoroPhase,
    pub next: PomodoroPhase,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PomodoroSnapshot {
    pub phase: PomodoroPhase,
    pub status: PomodoroStatus,
    pub remaining_secs: u32,
    pub total_secs: u32,
    pub formatted: String,
    pub progress: f32,
    pub session: u32,
    pub sessions_before_long: u32,
    pub focus_mins: u32,
    pub short_break_mins: u32,
    pub task_label: String,
}

#[derive(Debug, Clone)]
pub struct PomodoroEngine {
    phase: PomodoroPhase,
    status: PomodoroStatus,
    session: u32,
    focus_mins: u32,
    short_break_mins: u32,
    long_break_mins: u32,
    sessions_before_long: u32,
    task_label: String,
    remaining_secs: u32,
    ends_at: Option<DateTime<Utc>>,
}

impl Default for PomodoroEngine {
    fn default() -> Self {
        Self::new(
            DEFAULT_FOCUS_MINS,
            DEFAULT_SHORT_BREAK_MINS,
            DEFAULT_LONG_BREAK_MINS,
            DEFAULT_SESSIONS_BEFORE_LONG,
            DEFAULT_TASK_LABEL.to_string(),
        )
    }
}

impl PomodoroEngine {
    pub fn new(
        focus_mins: u32,
        short_break_mins: u32,
        long_break_mins: u32,
        sessions_before_long: u32,
        task_label: String,
    ) -> Self {
        let focus = clamp_focus_mins(focus_mins);
        Self {
            phase: PomodoroPhase::Focus,
            status: PomodoroStatus::Ready,
            session: 1,
            focus_mins: focus,
            short_break_mins: clamp_short_break_mins(short_break_mins),
            long_break_mins: clamp_long_break_mins(long_break_mins),
            sessions_before_long: clamp_sessions(sessions_before_long),
            task_label: sanitize_task_label(&task_label),
            remaining_secs: focus * 60,
            ends_at: None,
        }
    }

    pub fn apply_config(
        &mut self,
        focus_mins: u32,
        short_break_mins: u32,
        long_break_mins: u32,
        sessions_before_long: u32,
        task_label: &str,
    ) {
        self.focus_mins = clamp_focus_mins(focus_mins);
        self.short_break_mins = clamp_short_break_mins(short_break_mins);
        self.long_break_mins = clamp_long_break_mins(long_break_mins);
        self.sessions_before_long = clamp_sessions(sessions_before_long);
        self.task_label = sanitize_task_label(task_label);
        if self.session > self.sessions_before_long {
            self.session = 1;
        }
        if self.status == PomodoroStatus::Ready {
            self.remaining_secs = self.phase_duration_secs(self.phase);
        }
    }

    pub fn is_running(&self) -> bool {
        self.status == PomodoroStatus::Running
    }

    pub fn phase_duration_secs(&self, phase: PomodoroPhase) -> u32 {
        match phase {
            PomodoroPhase::Focus => self.focus_mins * 60,
            PomodoroPhase::ShortBreak => self.short_break_mins * 60,
            PomodoroPhase::LongBreak => self.long_break_mins * 60,
        }
    }

    pub fn remaining_secs(&self, now: DateTime<Utc>) -> u32 {
        match (self.status, self.ends_at) {
            (PomodoroStatus::Running, Some(end)) => {
                let diff = (end - now).num_milliseconds();
                if diff <= 0 {
                    0
                } else {
                    ((diff + 999) / 1000) as u32
                }
            }
            _ => self.remaining_secs,
        }
    }

    pub fn apply_action(&mut self, action: PomodoroAction, now: DateTime<Utc>) {
        match action {
            PomodoroAction::Start => self.start(now),
            PomodoroAction::Pause => self.pause(now),
            PomodoroAction::Toggle => {
                if self.status == PomodoroStatus::Running {
                    self.pause(now);
                } else {
                    self.start(now);
                }
            }
            PomodoroAction::Reset => self.reset(),
            PomodoroAction::Skip => {
                self.advance_phase();
            }
            PomodoroAction::SetPreset { minutes } => {
                self.focus_mins = clamp_focus_mins(minutes);
                self.phase = PomodoroPhase::Focus;
                self.status = PomodoroStatus::Ready;
                self.remaining_secs = self.focus_mins * 60;
                self.ends_at = None;
            }
            PomodoroAction::SetTask { label } => {
                self.task_label = sanitize_task_label(&label);
            }
        }
    }

    fn start(&mut self, now: DateTime<Utc>) {
        if self.status == PomodoroStatus::Running {
            return;
        }
        if self.remaining_secs == 0 {
            self.remaining_secs = self.phase_duration_secs(self.phase);
        }
        self.ends_at = Some(now + Duration::seconds(self.remaining_secs as i64));
        self.status = PomodoroStatus::Running;
    }

    fn pause(&mut self, now: DateTime<Utc>) {
        if self.status != PomodoroStatus::Running {
            return;
        }
        self.remaining_secs = self.remaining_secs(now);
        self.ends_at = None;
        self.status = if self.remaining_secs == 0 {
            PomodoroStatus::Ready
        } else {
            PomodoroStatus::Paused
        };
    }

    fn reset(&mut self) {
        self.status = PomodoroStatus::Ready;
        self.remaining_secs = self.phase_duration_secs(self.phase);
        self.ends_at = None;
    }

    fn advance_phase(&mut self) -> PomodoroCompletion {
        let completed = self.phase;
        let next = match completed {
            PomodoroPhase::Focus => {
                if self.session >= self.sessions_before_long {
                    PomodoroPhase::LongBreak
                } else {
                    PomodoroPhase::ShortBreak
                }
            }
            PomodoroPhase::ShortBreak => {
                self.session = (self.session + 1).min(self.sessions_before_long);
                PomodoroPhase::Focus
            }
            PomodoroPhase::LongBreak => {
                self.session = 1;
                PomodoroPhase::Focus
            }
        };
        self.phase = next;
        self.status = PomodoroStatus::Ready;
        self.remaining_secs = self.phase_duration_secs(next);
        self.ends_at = None;
        PomodoroCompletion { completed, next }
    }

    pub fn tick(&mut self, now: DateTime<Utc>) -> Option<PomodoroCompletion> {
        if self.status != PomodoroStatus::Running {
            return None;
        }
        if self.remaining_secs(now) == 0 {
            return Some(self.advance_phase());
        }
        None
    }

    pub fn snapshot(&self, now: DateTime<Utc>) -> PomodoroSnapshot {
        let total = self.phase_duration_secs(self.phase).max(1);
        let remaining = self.remaining_secs(now).min(total);
        let elapsed = total.saturating_sub(remaining);
        let progress = (elapsed as f32 / total as f32).clamp(0.0, 1.0);
        PomodoroSnapshot {
            phase: self.phase,
            status: self.status,
            remaining_secs: remaining,
            total_secs: total,
            formatted: format_mm_ss(remaining),
            progress,
            session: self.session,
            sessions_before_long: self.sessions_before_long,
            focus_mins: self.focus_mins,
            short_break_mins: self.short_break_mins,
            task_label: self.task_label.clone(),
        }
    }
}

pub fn format_mm_ss(total_secs: u32) -> String {
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{:02}:{:02}", mins, secs)
}

pub fn clamp_focus_mins(mins: u32) -> u32 {
    mins.clamp(5, 120)
}

pub fn clamp_short_break_mins(mins: u32) -> u32 {
    mins.clamp(1, 30)
}

pub fn clamp_long_break_mins(mins: u32) -> u32 {
    mins.clamp(5, 60)
}

pub fn clamp_sessions(count: u32) -> u32 {
    count.clamp(2, 8)
}

pub fn sanitize_task_label(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        DEFAULT_TASK_LABEL.to_string()
    } else {
        trimmed.chars().take(40).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn start_pause_resume_and_complete_cycles_phases() {
        let t0 = Utc.with_ymd_and_hms(2026, 12, 16, 10, 0, 0).unwrap();
        let mut engine = PomodoroEngine::new(25, 5, 15, 2, "Deep work".into());
        assert_eq!(engine.snapshot(t0).formatted, "25:00");
        assert_eq!(engine.snapshot(t0).status, PomodoroStatus::Ready);

        engine.apply_action(PomodoroAction::Start, t0);
        let t1 = t0 + Duration::seconds(47);
        let snap1 = engine.snapshot(t1);
        assert_eq!(snap1.status, PomodoroStatus::Running);
        assert_eq!(snap1.formatted, "24:13");
        assert!(snap1.progress > 0.03 && snap1.progress < 0.04);

        engine.apply_action(PomodoroAction::Pause, t1);
        let t2 = t1 + Duration::seconds(120);
        assert_eq!(engine.snapshot(t2).status, PomodoroStatus::Paused);
        assert_eq!(engine.snapshot(t2).formatted, "24:13");

        engine.apply_action(PomodoroAction::Toggle, t2);
        let end = t2 + Duration::seconds(24 * 60 + 13);
        let done = engine.tick(end);
        assert_eq!(
            done,
            Some(PomodoroCompletion {
                completed: PomodoroPhase::Focus,
                next: PomodoroPhase::ShortBreak
            })
        );
        assert_eq!(engine.snapshot(end).formatted, "05:00");
        assert_eq!(engine.snapshot(end).status, PomodoroStatus::Ready);

        // Skip short break -> session 2 focus -> skip -> long break
        engine.apply_action(PomodoroAction::Skip, end);
        assert_eq!(engine.snapshot(end).phase, PomodoroPhase::Focus);
        assert_eq!(engine.snapshot(end).session, 2);
        engine.apply_action(PomodoroAction::Skip, end);
        assert_eq!(engine.snapshot(end).phase, PomodoroPhase::LongBreak);
        assert_eq!(engine.snapshot(end).formatted, "15:00");
        engine.apply_action(PomodoroAction::Skip, end);
        assert_eq!(engine.snapshot(end).phase, PomodoroPhase::Focus);
        assert_eq!(engine.snapshot(end).session, 1);
    }

    #[test]
    fn set_preset_resets_to_ready_focus_duration() {
        let t0 = Utc.with_ymd_and_hms(2026, 12, 16, 10, 0, 0).unwrap();
        let mut engine = PomodoroEngine::default();
        engine.apply_action(PomodoroAction::Start, t0);
        engine.apply_action(PomodoroAction::SetPreset { minutes: 45 }, t0);
        let snap = engine.snapshot(t0);
        assert_eq!(snap.status, PomodoroStatus::Ready);
        assert_eq!(snap.phase, PomodoroPhase::Focus);
        assert_eq!(snap.focus_mins, 45);
        assert_eq!(snap.formatted, "45:00");
    }
}
