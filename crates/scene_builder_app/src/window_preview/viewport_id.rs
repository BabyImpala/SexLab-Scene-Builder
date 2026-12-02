//! The preview's viewport id and a helper to wake it from background threads.

use egui::{Context, ViewportId};

pub(crate) fn preview_id() -> ViewportId {
    ViewportId::from_hash_of("hkx_preview")
}

/// For background work: wake the main window and the preview when it finishes.
pub(crate) fn repaint_hook(ctx: &Context) -> impl FnOnce() + Send + 'static {
    let ctx = ctx.clone();
    move || {
        ctx.request_repaint_of(preview_id());
        ctx.request_repaint();
    }
}
