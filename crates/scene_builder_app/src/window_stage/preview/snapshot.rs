//! What the stage editor tells the preview about the stage being edited.

use scene_builder_core::package::project::scene::stage::Stage;

/// The stage being edited, as far as the preview cares.
#[derive(Clone, Default)]
pub(crate) struct StageSnapshot {
    /// `events[position][event slot]`; slot 0 is the animation, more are a sequence.
    pub events: Vec<Vec<String>>,
    pub active_tab: usize,
    /// Which event of the active position to show (sequence animations).
    pub active_event: usize,
    pub version: u64,
}

impl StageSnapshot {
    /// Returns true if anything the preview shows has changed.
    pub fn update(&mut self, stage: &Stage, active_tab: usize) -> bool {
        let events: Vec<Vec<String>> = stage.positions.iter().map(|p| p.event.clone()).collect();
        let mut changed = false;
        if events != self.events {
            self.events = events;
            changed = true;
        }
        if active_tab != self.active_tab {
            self.active_tab = active_tab;
            self.active_event = 0;
            changed = true;
        }
        if changed {
            self.version += 1;
        }
        changed
    }
}
