//! OStim pack import.

pub mod anim_dir;
pub mod cast;
pub mod checks;
pub mod discover;
pub mod group;
pub mod links;
pub mod parse;
pub mod position;
pub mod scene;
pub mod stage;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::definitions::NanoID;
use crate::progress::Progress;
use crate::project::ostim::export::extras::pack_icons;
use crate::project::package::Package;

pub struct ImportedPack {
    pub package: Package,
    pub warnings: Vec<String>,
}

pub fn import_ostim_pack(
    path: &Path,
    progress: Option<&dyn Progress>,
) -> Result<ImportedPack, String> {
    let report = |message: &str, fraction: f32| {
        if let Some(progress) = progress {
            progress.set_message(message);
            progress.set_fraction(fraction);
        }
    };
    report("Finding scenes", 0.0);
    let add_on = discover::is_add_on(path).map_err(|e| e.to_string())?;
    // An add-on has no meshes of its own: its animations come from the install folder next to it.
    let asset_root = if add_on {
        path.parent().unwrap_or(path)
    } else {
        path
    };
    let roots = if add_on {
        discover::scene_roots(asset_root)
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter(|r| r.dir.starts_with(path))
            .collect::<Vec<_>>()
    } else {
        discover::scene_roots(path).map_err(|e| e.to_string())?
    };
    let mut warnings = Vec::new();
    if add_on {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        warnings.push(format!(
            "Add-on option {name}: animations taken from the install next to it"
        ));
    }

    report("Reading nodes", 0.1);
    let nodes = parse::parse_nodes(&roots, &mut warnings);
    if nodes.is_empty() {
        return Err(format!("No OStim scenes found under {}", path.display()));
    }

    let modpack = nodes
        .iter()
        .find_map(|n| {
            n.json
                .get("modpack")
                .or_else(|| n.json.get("modPack"))
                .and_then(Value::as_str)
        })
        .map(str::to_string);

    report("Building scenes", 0.5);
    let mut groups = group::group_nodes(nodes);
    groups.retain(|group| {
        let has_actors = group.first().is_some_and(|n| n.actors().next().is_some());
        if !has_actors {
            for node in group {
                warnings.push(format!("Skipped {}: no actors", node.id));
            }
        }
        has_actors
    });
    let ids: Vec<Vec<NanoID>> = groups
        .iter()
        .map(|g| g.iter().map(|_| NanoID::new_nanoid()).collect())
        .collect();
    let mut scenes: Vec<_> = groups
        .iter()
        .zip(&ids)
        .map(|(group, ids)| scene::scene(group, ids, &mut warnings))
        .collect();

    report("Linking scenes", 0.8);
    links::connect(&mut scenes, &groups, &ids, &mut warnings).map_err(|e| e.to_string())?;

    let mut package = Package::new();
    package.pack_name = modpack.unwrap_or_else(|| {
        path.file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default()
    });
    package
        .ostim
        .insert("source".into(), path.to_string_lossy().into_owned().into());
    // Kept in the project so the icon picker works without the source folder.
    let icons = pack_icons(path);
    if !icons.is_empty() {
        package.ostim.insert("icons".into(), icons.into());
    }
    if add_on {
        package.ostim.insert("add_on".into(), true.into());
    }
    let mut folders = anim_dir::animation_folders(asset_root);
    if folders.as_ref().is_ok_and(Vec::is_empty) {
        // Meshes can sit above the folder that was picked, in the data root it belongs to.
        if let Some(meshes) = anim_dir::meshes_above(asset_root) {
            warnings.push(format!(
                "No animations in the folder, read {}",
                meshes.display()
            ));
            folders = anim_dir::animation_folders(&meshes);
        }
    }
    match folders {
        Ok(names) if names.len() == 1 => package.anim_dir_name.clone_from(&names[0]),
        Ok(names) if names.len() > 1 => warnings.push(format!(
            "AnimDir Name left empty: {} animation folders in the pack",
            names.len()
        )),
        Ok(_) => warnings
            .push("No animation folder found, so exports will not include animations".into()),
        Err(error) => warnings.push(format!("AnimDir Name not read: {error}")),
    }

    let mut names = HashSet::new();
    for mut scene in scenes {
        let base = scene.name.clone();
        let mut count = 1;
        while !names.insert(scene.name.clone()) {
            count += 1;
            scene.name = format!("{base} ({count})");
        }
        scene.refresh_has_warnings();
        package.scenes.insert(scene.id.clone(), scene);
    }
    package.dedupe_stage_ids();
    report("Done", 1.0);
    checks::run(&mut package, path, &mut warnings);
    Ok(ImportedPack { package, warnings })
}

/// Imports one pack folder, logging its warnings.
pub fn load_ostim_pack(path: &Path) -> Result<Package, String> {
    let imported = import_ostim_pack(path, None)?;
    for warning in &imported.warnings {
        log::warn!("{warning}");
    }
    Ok(imported.package)
}

/// Imports a group of pack folders that share an AnimDir Name as one package. Each folder is imported
/// and absorbed into the first. A folder that fails is skipped with a warning; the call fails only when
/// none of them import.
pub fn import_ostim_packs(
    paths: &[PathBuf],
    progress: Option<&dyn Progress>,
) -> Result<ImportedPack, String> {
    if paths.is_empty() {
        return Err("No OStim pack folders to import".into());
    }
    let mut combined: Option<ImportedPack> = None;
    let mut failures = Vec::new();
    for path in paths {
        match import_ostim_pack(path, progress) {
            Ok(imported) => match combined.as_mut() {
                None => combined = Some(imported),
                Some(acc) => {
                    acc.package.absorb(imported.package, &mut acc.warnings);
                    acc.warnings.extend(imported.warnings);
                }
            },
            Err(error) => failures.push(format!("{}: {error}", path.display())),
        }
    }
    let mut imported = combined.ok_or_else(|| failures.join("; "))?;
    imported
        .warnings
        .extend(failures.into_iter().map(|failure| format!("Skipped {failure}")));
    Ok(imported)
}

#[cfg(test)]
#[path = "../../../../tests/unit/project/ostim/import/mod.rs"]
mod tests;
