//! `.slsb.json` project file: load, save, export and version migration.

use std::io::{BufReader, BufWriter};
use std::path::{Path, PathBuf};
use std::{fmt, fs};

use serde::{Deserializer, de};

use crate::project::constants::VERSION;
use crate::project::package::Package;
use crate::project::package::scene::Scene;
use crate::project::package::scene::position::Position;
use crate::project::package::scene::stage::Stage;

impl Package {
    pub fn from_file(file: std::fs::File) -> Result<Package, String> {
        serde_json::from_reader(BufReader::new(file))
            .map_err(|e| e.to_string())
            .and_then(|mut package: Package| {
                if package.version < VERSION {
                    package.update_to_latest_version()?;
                }
                log::info!("Loaded project {}", package.pack_name);
                Ok(package)
            })
    }

    pub(crate) fn update_to_latest_version(&mut self) -> Result<(), String> {
        for (_, scene) in &mut self.scenes {
            if let Err(e) = scene.update_to_latest_version(self.version) {
                return Err(format!("Failed to update scene {}: {}", scene.id.0, e));
            }
        }
        self.version = VERSION;
        Ok(())
    }

    pub fn load_from_path(path: PathBuf) -> Result<Package, String> {
        let mut pack = Package::from_file(fs::File::open(&path).map_err(|e| e.to_string())?)?;
        pack.pack_path = path;
        Ok(pack)
    }

    pub fn write(&mut self, path: PathBuf) -> Result<(), String> {
        let file = fs::File::create(&path).map_err(|e| e.to_string())?;
        serde_json::to_writer_pretty(BufWriter::new(file), self).map_err(|e| e.to_string())?;
        self.pack_path = path;
        log::info!("Saved project {}", self.pack_name);
        Ok(())
    }

    /// Writes this pack's project file as `<dir>/<PackName>.slsb.json`.
    pub(crate) fn write_slsb_json_to(&self, dir: &Path) -> Result<(), std::io::Error> {
        fs::create_dir_all(dir)?;
        let file = fs::File::create(dir.join(format!("{}.slsb.json", self.fnis_mod_name())))?;
        serde_json::to_writer_pretty(BufWriter::new(file), self)?;
        Ok(())
    }
}

impl Scene {
    pub fn update_to_latest_version(&mut self, old_version: u8) -> Result<&mut Self, String> {
        for stage in &mut self.stages {
            stage.update_to_latest_version(old_version)?;
        }
        if old_version <= 3 {
            // v4: PositionInfo is stored explicitly on the Scene.
            self.positions = self
                .stages
                .first()
                .ok_or("No stages found in Scene")?
                .positions
                .iter()
                .map(|pos| pos.extract_position_info())
                .collect();
        }
        Ok(self)
    }
}

impl Stage {
    pub fn update_to_latest_version(&mut self, old_version: u8) -> Result<(), String> {
        for pos in &mut self.positions {
            pos.update_to_latest_version(old_version)?;
        }
        Ok(())
    }
}

impl Position {
    pub fn update_to_latest_version(&mut self, old_version: u8) -> Result<(), String> {
        if old_version <= 3 {
            self.climax = self.extra.climax;
            self.tags = self.extra.custom.clone();
        }
        Ok(())
    }
}

/// Accepts a string or a list for `event` in source JSON/YAML.
struct DeserializeVecOrString;
impl<'de> de::Visitor<'de> for DeserializeVecOrString {
    type Value = Vec<String>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a vector or a string")
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: de::SeqAccess<'de>,
    {
        let mut ret = Vec::new();
        while let Some(data) = seq.next_element()? {
            ret.push(data);
        }
        Ok(ret)
    }

    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(vec![v.to_string()])
    }
}

pub(crate) fn deserialize_vec_or_string<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    deserializer.deserialize_any(DeserializeVecOrString)
}
