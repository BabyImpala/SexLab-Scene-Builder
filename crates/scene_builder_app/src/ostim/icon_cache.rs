//! Thumbnails of the navigation icons, decoded from their `.dds` files when first shown.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use scene_builder_core::project::ostim::export::extras::pack_icon_files;
use scene_builder_core::project::ostim::library::OstimLibrary;

const SIZE: f32 = 24.0;

#[derive(Default)]
pub(crate) struct IconCache {
    /// The pack source folder `files` was built for.
    source: Option<String>,
    files: HashMap<String, PathBuf>,
    textures: HashMap<PathBuf, Option<egui::TextureHandle>>,
}

impl IconCache {
    pub fn refresh(&mut self, source: &str, library: &OstimLibrary) {
        if self.source.as_deref() == Some(source) {
            return;
        }
        self.source = Some(source.to_string());
        self.files = library.icons.clone().into_iter().collect();
        if !source.is_empty() {
            self.files.extend(pack_icon_files(Path::new(source)));
        }
    }

    /// Draws the icon, or leaves its space empty when there is no readable file.
    pub fn show(&mut self, ui: &mut egui::Ui, name: &str) {
        let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(SIZE), egui::Sense::hover());
        if !ui.is_rect_visible(rect) {
            return;
        }
        let Some(path) = self.files.get(name) else {
            return;
        };
        let texture = self
            .textures
            .entry(path.clone())
            .or_insert_with(|| load(ui.ctx(), path));
        if let Some(texture) = texture {
            // The icons are light on transparent, so they need a dark backing.
            ui.painter().rect_filled(rect, 3.0, egui::Color32::from_gray(40));
            egui::Image::new(&*texture).paint_at(ui, rect);
        }
    }
}

fn load(ctx: &egui::Context, path: &Path) -> Option<egui::TextureHandle> {
    let file = fs::File::open(path).ok()?;
    let mut decoder = dds::Decoder::new(file)
        .map_err(|e| log::warn!("Icon {}: {e:?}", path.display()))
        .ok()?;
    if !decoder.layout().is_texture() {
        log::warn!("Icon {}: not a single texture", path.display());
        return None;
    }
    let size = decoder.main_size();
    let mut rgba = vec![0_u8; size.pixels() as usize * 4];
    let view = dds::ImageViewMut::new(&mut rgba, size, dds::ColorFormat::RGBA_U8)
        .expect("buffer is sized for the surface");
    decoder
        .read_surface(view)
        .map_err(|e| log::warn!("Icon {}: {e:?}", path.display()))
        .ok()?;
    let pixels = egui::ColorImage::from_rgba_unmultiplied(
        [size.width as usize, size.height as usize],
        &rgba,
    );
    Some(ctx.load_texture(path.to_string_lossy(), pixels, egui::TextureOptions::LINEAR))
}
