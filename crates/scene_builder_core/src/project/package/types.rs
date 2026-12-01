use serde::{Deserialize, Serialize};

/// Current package serialization version.
pub const VERSION: u8 = 4;

/// SLSB stores fixed-length stage timers in milliseconds; SLAL JSON uses seconds.
pub const MS_PER_SECOND: f32 = 1000.0;

/// `.slr` registry folder under the export root.
pub const SLR_REGISTRY_DIR: &str = "SKSE/SexLab/Registry";

/// SLAL animation JSON folder under the export root.
pub const SLAL_JSON_DIR: &str = "SLAnims/json";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportKind {
    SLSB,
    SLAL,
    Both,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct EnrichSummary {
    pub files: usize,
    pub animations_in_source: usize,
    pub scenes_enriched: usize,
    pub positions_updated: usize,
    pub unmatched_ids: Vec<String>,
}

impl EnrichSummary {
    pub fn message(&self) -> String {
        self.message_labeled("Source files", "Animations in source")
    }

    pub fn message_fnis(&self) -> String {
        self.message_labeled("AnimList files", "Events with AnimObjects")
    }

    fn message_labeled(&self, files_label: &str, anims_label: &str) -> String {
        let mut msg = format!(
            "{}: {}\n{}: {}\nScenes enriched: {}\nPositions updated: {}",
            files_label,
            self.files,
            anims_label,
            self.animations_in_source,
            self.scenes_enriched,
            self.positions_updated
        );
        if !self.unmatched_ids.is_empty() {
            let preview: Vec<_> = self
                .unmatched_ids
                .iter()
                .take(12)
                .cloned()
                .collect();
            msg.push_str(&format!(
                "\nUnmatched ({}): {}",
                self.unmatched_ids.len(),
                preview.join(", ")
            ));
            if self.unmatched_ids.len() > 12 {
                msg.push_str(", …");
            }
        }
        msg
    }
}
