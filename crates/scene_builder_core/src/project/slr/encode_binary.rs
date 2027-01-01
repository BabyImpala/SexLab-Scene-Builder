//! `.slr` binary writer: the `EncodeBinary` trait, every record layout and the file output.

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::Path;

use crate::definitions::racekeys::get_race_key_bytes;
use crate::definitions::{FurnitureData, NanoID, Node, Offset, Sex, Stripping, as_furniture};
use crate::project::constants::SLR_REGISTRY_DIR;
use crate::project::package::Package;
use crate::project::package::scene::Scene;
use crate::project::package::scene::position::Position;
use crate::project::package::scene::position_info::PositionInfo;
use crate::project::package::scene::stage::Stage;

/// Fixed-point scale for `f32` fields (3 decimal places).
const FIXED_POINT_SCALE: f32 = 1000.0;

/// Fixed-point `i32` encoding for `f32` fields.
pub(crate) fn fixed_point_i32(value: f32) -> i32 {
    (value * FIXED_POINT_SCALE).round() as i32
}

pub trait EncodeBinary {
    fn get_byte_size(&self) -> usize;
    fn write_byte(&self, buf: &mut Vec<u8>);
}

impl EncodeBinary for String {
    fn get_byte_size(&self) -> usize {
        size_of::<u64>() + self.len() // u64 for length + string bytes
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        let len = self.len() as u64;
        buf.extend_from_slice(&len.to_be_bytes());
        buf.extend_from_slice(self.as_bytes());
    }
}

impl EncodeBinary for f32 {
    fn get_byte_size(&self) -> usize {
        size_of::<f32>()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        buf.extend_from_slice(&fixed_point_i32(*self).to_be_bytes());
    }
}

impl EncodeBinary for bool {
    fn get_byte_size(&self) -> usize {
        size_of::<bool>()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        buf.push(*self as u8);
    }
}

impl EncodeBinary for u8 {
    fn get_byte_size(&self) -> usize {
        size_of::<u8>()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        buf.push(*self);
    }
}

impl EncodeBinary for u32 {
    fn get_byte_size(&self) -> usize {
        size_of::<u32>()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        buf.extend_from_slice(&self.to_be_bytes());
    }
}

impl EncodeBinary for u64 {
    fn get_byte_size(&self) -> usize {
        size_of::<u64>()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        buf.extend_from_slice(&self.to_be_bytes());
    }
}

impl<T: EncodeBinary> EncodeBinary for Vec<T> {
    fn get_byte_size(&self) -> usize {
        size_of::<u64>() + self.iter().map(|item| item.get_byte_size()).sum::<usize>()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        let len = self.len() as u64;
        buf.extend_from_slice(&len.to_be_bytes());
        for item in self {
            item.write_byte(buf);
        }
    }
}

impl<K: EncodeBinary, V: EncodeBinary> EncodeBinary for HashMap<K, V> {
    fn get_byte_size(&self) -> usize {
        size_of::<u64>()
            + self
                .iter()
                .map(|(key, value)| key.get_byte_size() + value.get_byte_size())
                .sum::<usize>()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        let len = self.len() as u64;
        buf.extend_from_slice(&len.to_be_bytes());
        for (key, value) in self {
            key.write_byte(buf);
            value.write_byte(buf);
        }
    }
}

impl Scene {
    /// Whether SLR export includes this scene: in the `.slr`, the AnimLists and so the behaviors
    /// and copied animations.
    pub(crate) fn is_in_slr(&self) -> bool {
        !self.has_warnings && !self.stages.is_empty()
    }
}

/// Allow semver dots in `.slr` version segments.
pub fn sanitize_slr_version(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim_matches(|c| c == '_' || c == '.')
        .to_string();
    cleaned
        .split('_')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("_")
}

impl Package {
    /// `.slr` stem: `PackName` or `PackName_Version`.
    pub fn slr_file_stem(&self) -> String {
        let base = self.fnis_mod_name();
        let ver = sanitize_slr_version(&self.pack_version);
        if ver.is_empty() {
            base
        } else {
            format!("{base}_{ver}")
        }
    }

    /// Write the `.slr` binary registry file.
    pub fn write_binary_file(&self, root_dir: &Path) -> Result<(), std::io::Error> {
        let target_dir = root_dir.join(SLR_REGISTRY_DIR);
        let project_name = format!("{}.slr", self.slr_file_stem());
        let mut buf: Vec<u8> = Vec::new();
        buf.reserve(self.get_byte_size());
        log::info!(
            "Writing binary file for project {} with size {} at {}",
            project_name,
            buf.capacity(),
            target_dir.to_str().unwrap_or("Unknown path")
        );
        self.write_byte(&mut buf);
        fs::create_dir_all(&target_dir)?;
        fs::File::create(target_dir.join(project_name))?.write_all(&buf)?;
        Ok(())
    }
}

impl EncodeBinary for Package {
    fn get_byte_size(&self) -> usize {
        self.version.get_byte_size()
            + self.pack_name.get_byte_size()
            + self.pack_author.get_byte_size()
            + self.prefix_hash.get_byte_size()
            + self
                .scenes
                .iter()
                .filter(|(_, scene)| scene.is_in_slr())
                .fold(size_of::<u64>(), |acc, (_, scene)| {
                    acc + scene.get_byte_size()
                })
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        self.version.write_byte(buf);
        self.pack_name.write_byte(buf);
        self.pack_author.write_byte(buf);
        self.prefix_hash.write_byte(buf);
        let valid_scenes: Vec<_> = self.scenes.values().filter(|scene| scene.is_in_slr()).collect();
        (valid_scenes.len() as u64).write_byte(buf);
        for scene in valid_scenes {
            scene.write_byte(buf);
        }
    }
}

impl EncodeBinary for Scene {
    fn get_byte_size(&self) -> usize {
        let stages_size: usize = std::mem::size_of::<u64>()
            + self
                .stages
                .iter()
                .map(|s| s.byte_size_with_scene_tags(&self.tags))
                .sum::<usize>();
        self.id.get_byte_size()
            + self.name.get_byte_size()
            + self.positions.get_byte_size()
            + stages_size
            + self.furniture.get_byte_size()
            + self.private.get_byte_size()
            + self.graph.get_byte_size()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        self.id.write_byte(buf);
        self.name.write_byte(buf);
        self.positions.write_byte(buf);
        // The .slr v4 format stores tags per stage, so scene tags are merged into each stage.
        (self.stages.len() as u64).write_byte(buf);
        for stage in &self.stages {
            stage.write_byte_with_scene_tags(&self.tags, buf);
        }
        self.graph.write_byte(buf);
        self.furniture.write_byte(buf);
        self.private.write_byte(buf);
    }
}

impl Stage {
    /// Normalized tags written to `.slr`: scene tags, then stage tags.
    pub(crate) fn merged_binary_tags(&self, scene_tags: &[String]) -> Vec<String> {
        let mut out = Vec::with_capacity(scene_tags.len() + self.tags.len());
        for tag in scene_tags.iter().chain(self.tags.iter()) {
            let norm: String = tag
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect::<String>()
                .to_lowercase();
            if !norm.is_empty() && !out.contains(&norm) {
                out.push(norm);
            }
        }
        out
    }

    pub(crate) fn byte_size_with_scene_tags(&self, scene_tags: &[String]) -> usize {
        self.id.get_byte_size()
            + self.positions.get_byte_size()
            + self.extra.fixed_len.get_byte_size()
            + self.extra.nav_text.get_byte_size()
            + self.merged_binary_tags(scene_tags).get_byte_size()
    }

    pub(crate) fn write_byte_with_scene_tags(&self, scene_tags: &[String], buf: &mut Vec<u8>) {
        self.id.write_byte(buf);
        self.positions.write_byte(buf);
        self.extra.fixed_len.write_byte(buf);
        self.extra.nav_text.write_byte(buf);
        self.merged_binary_tags(scene_tags).write_byte(buf);
    }
}

impl EncodeBinary for Stage {
    fn get_byte_size(&self) -> usize {
        self.byte_size_with_scene_tags(&[])
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        self.write_byte_with_scene_tags(&[], buf);
    }
}

impl EncodeBinary for Position {
    fn get_byte_size(&self) -> usize {
        assert!(!self.event.is_empty(), "Event list should not be empty");
        self.event.first().map_or(0, |e| e.get_byte_size())
            + self.climax.get_byte_size()
            + self.offset.get_byte_size()
            + self.strip_data.get_byte_size()
            + self.tags.get_byte_size()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        // Only save initial event, all others are called by Havok
        assert!(!self.event.is_empty(), "Event list should not be empty");
        self.event.first().unwrap().write_byte(buf);
        self.climax.write_byte(buf);
        self.offset.write_byte(buf);
        self.strip_data.write_byte(buf);
        self.tags.write_byte(buf);
    }
}

impl EncodeBinary for PositionInfo {
    fn get_byte_size(&self) -> usize {
        self.sex.get_byte_size() +
        self.race.get_byte_size() +
        size_of::<bool>() * 3 + // submissive, vampire, dead
        size_of::<f32>() // scale
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        buf.push(get_race_key_bytes(&self.race).unwrap());
        self.sex.write_byte(buf);
        self.scale.write_byte(buf);
        buf.push(
            (1 << 0) * self.submissive as u8
                + (1 << 1) * self.vampire as u8
                + (1 << 2) * self.dead as u8,
        );
    }
}

impl EncodeBinary for NanoID {
    fn get_byte_size(&self) -> usize {
        Self::assert_valid_len(self.0.len());
        self.0.len()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        buf.extend_from_slice(self.0.as_bytes());
    }
}

impl EncodeBinary for Node {
    fn get_byte_size(&self) -> usize {
        self.dest.get_byte_size()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        self.dest.write_byte(buf);
    }
}

impl EncodeBinary for FurnitureData {
    fn get_byte_size(&self) -> usize {
        self.furni_types.get_byte_size()
            + self.allow_bed.get_byte_size()
            + self.offset.get_byte_size()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        let furni_bytes = as_furniture(&self.furni_types);
        buf.extend_from_slice(&furni_bytes.bits().to_be_bytes());
        self.allow_bed.write_byte(buf);
        self.offset.write_byte(buf);
    }
}

impl EncodeBinary for Sex {
    fn get_byte_size(&self) -> usize {
        size_of::<u8>()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        if !self.male && !self.female && !self.futa {
            panic!("Empty Sex definition");
        }
        buf.push(
            (1 << 0) * self.male as u8 + (1 << 1) * self.female as u8 + (1 << 2) * self.futa as u8,
        );
    }
}

impl EncodeBinary for Offset {
    fn get_byte_size(&self) -> usize {
        size_of::<Offset>()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        for value in [self.x, self.y, self.z, self.r] {
            buf.extend_from_slice(&fixed_point_i32(value).to_be_bytes());
        }
    }
}

impl EncodeBinary for Stripping {
    fn get_byte_size(&self) -> usize {
        size_of::<u8>()
    }

    fn write_byte(&self, buf: &mut Vec<u8>) {
        if self.default {
            buf.push(1 << 7);
        } else if self.everything {
            buf.push(u8::MAX);
        } else if self.nothing {
            buf.push(u8::MIN);
        } else {
            buf.push(self.helmet as u8 + 2 * self.gloves as u8 + 4 * self.boots as u8);
        }
    }
}
