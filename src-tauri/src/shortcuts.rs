use std::sync::Mutex;

use serde::Serialize;
use tauri::State;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ShortcutStatus {
    pub notch: bool,
    pub screenshot: bool,
}

pub struct ShortcutState {
    status: Mutex<ShortcutStatus>,
}

impl ShortcutState {
    pub fn new(notch: bool, screenshot: bool) -> Self {
        Self {
            status: Mutex::new(ShortcutStatus { notch, screenshot }),
        }
    }

    pub fn snapshot(&self) -> ShortcutStatus {
        self.status
            .lock()
            .map(|status| status.clone())
            .unwrap_or(ShortcutStatus {
                notch: false,
                screenshot: false,
            })
    }
}

#[tauri::command]
pub fn shortcut_status(state: State<'_, ShortcutState>) -> ShortcutStatus {
    state.snapshot()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_reports_registration_results() {
        let state = ShortcutState::new(true, false);
        assert_eq!(
            state.snapshot(),
            ShortcutStatus {
                notch: true,
                screenshot: false,
            }
        );
    }
}
