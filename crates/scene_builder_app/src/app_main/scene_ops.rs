use super::app_base::SceneBuilderApp;
use crate::app_prefs::constants;
use crate::ui_element::toasts::ToastKind;
use crate::window_graph::nodes_layout;
use egui::Context;
use scene_builder_core::{
    definitions::NanoID, definitions::Node as GraphNode, package::project::scene::stage::Stage,
    package::project::scene::Scene,
};

impl SceneBuilderApp {
    pub(crate) fn add_blank_scene(&mut self) {
        let mut scene = Scene::default();
        scene.name = format!("Scene {}", self.package.scenes.len() + 1);
        let stage = Stage::new(&scene);
        scene.root = stage.id.clone();
        nodes_layout::ensure_graph_node(&mut scene, &stage.id, 0);
        scene.stages.push(stage);
        scene.positions = scene
            .stages
            .first()
            .map(|s| {
                s.positions
                    .iter()
                    .map(|p| p.extract_position_info())
                    .collect()
            })
            .unwrap_or_default();
        let id = scene.id.clone();
        self.package.save_scene(scene);
        self.select_scene(id);
        self.mark_dirty();
    }

    /// Remove position `idx` from the scene and from every stage in it.
    pub(crate) fn remove_scene_position(&mut self, scene_id: &NanoID, idx: usize) {
        let Some(scene) = self.package.get_scene_mut(scene_id) else {
            return;
        };
        if scene.positions.len() <= 1 || idx >= scene.positions.len() {
            return;
        }
        scene.positions.remove(idx);
        for stage in &mut scene.stages {
            if idx < stage.positions.len() {
                stage.positions.remove(idx);
            }
        }
        // Undo snapshots cover stages but not `scene.positions`; replaying one would desync them.
        let view = Self::graph_view(&mut self.graph_views, scene_id);
        view.undo_stack.clear();
        view.redo_stack.clear();
        self.mark_dirty();
    }

    pub(crate) fn select_scene(&mut self, id: NanoID) {
        self.selected_scene = Some(id.clone());
        self.selected_stage = None;
        let gv = Self::graph_view(&mut self.graph_views, &id);
        gv.selected = None;
        gv.request_fit();
        if let Some(scene) = self.package.get_scene_mut(&id) {
            if nodes_layout::nodes_hashmap_all_stacked(scene)
                || nodes_layout::nodes_hashmap_all_origin(scene)
            {
                nodes_layout::arrange_all_graph_nodes(scene, None);
            }
        }
    }

    pub(crate) fn delete_stage_from_scene(&mut self, scene_id: &NanoID, stage_id: &NanoID) {
        let Some(scene) = self.package.get_scene_mut(scene_id) else {
            return;
        };
        Self::graph_view(&mut self.graph_views, scene_id).push_undo(scene);
        scene.stages.retain(|s| &s.id != stage_id);
        scene.graph.remove(stage_id);
        for node in scene.graph.values_mut() {
            node.dest.retain(|d| d != stage_id);
        }
        if scene.root == *stage_id {
            scene.root = scene
                .stages
                .first()
                .map(|s| s.id.clone())
                .unwrap_or_else(NanoID::new_nanoid);
        }
        if self.selected_stage.as_ref() == Some(stage_id) {
            self.selected_stage = None;
        }
        let gv = Self::graph_view(&mut self.graph_views, scene_id);
        if gv.selected.as_ref() == Some(stage_id) {
            gv.selected = None;
        }
        self.mark_dirty();
    }

    pub(crate) fn set_scene_root(&mut self, scene_id: &NanoID, stage_id: &NanoID) {
        let Some(scene) = self.package.get_scene_mut(scene_id) else {
            return;
        };
        if scene.stages.iter().any(|s| &s.id == stage_id) {
            scene.root = stage_id.clone();
            self.mark_dirty();
        }
    }

    pub(crate) fn add_stage_to_scene(&mut self, scene_id: &NanoID) -> Option<NanoID> {
        let scene = self.package.get_scene_mut(scene_id)?;
        Self::graph_view(&mut self.graph_views, scene_id).push_undo(scene);
        let stage = Stage::new(scene);
        let id = stage.id.clone();
        let idx = scene.stages.len();
        if scene.stages.is_empty() {
            scene.root = id.clone();
        } else if let Some(prev) = scene.stages.last() {
            let prev_id = prev.id.clone();
            nodes_layout::ensure_graph_node(scene, &prev_id, idx.saturating_sub(1));
            if let Some(node) = scene.graph.get_mut(&prev_id) {
                if node.dest.is_empty() {
                    node.dest.push(id.clone());
                }
            }
        }
        nodes_layout::ensure_graph_node(scene, &id, idx);
        scene.stages.push(stage);
        self.selected_stage = Some(id.clone());
        Self::graph_view(&mut self.graph_views, scene_id).selected = Some(id.clone());
        self.mark_dirty();
        Some(id)
    }

    /// Validate name/root/reachability, toast problems, then persist has_warnings.
    pub(crate) fn store_scene(&mut self, ctx: &Context, scene_id: &NanoID) {
        let Some(scene) = self.package.get_scene(scene_id) else {
            return;
        };
        let mut has_warnings = false;
        let mut do_save = true;
        if scene.name.trim().is_empty() {
            self.toasts.push(
                ctx,
                ToastKind::Error,
                "Missing Name",
                "Add a short, descriptive name to your scene.",
            );
            do_save = false;
        }
        let root_exists = scene.stages.iter().any(|s| s.id == scene.root);
        if !root_exists {
            self.toasts.push(
                ctx,
                ToastKind::Warning,
                "Missing Start Animation",
                "Choose the stage which the scene is supposed to start at.",
            );
            has_warnings = true;
        } else {
            // BFS from root across graph destinations.
            let mut visited = std::collections::HashSet::new();
            let mut queue = vec![scene.root.clone()];
            visited.insert(scene.root.clone());
            while let Some(id) = queue.pop() {
                if let Some(node) = scene.graph.get(&id) {
                    for dest in &node.dest {
                        if scene.stages.iter().any(|s| &s.id == dest)
                            && visited.insert(dest.clone())
                        {
                            queue.push(dest.clone());
                        }
                    }
                }
            }
            if visited.len() < scene.stages.len() {
                self.toasts.push(
                    ctx,
                    ToastKind::Warning,
                    "Unreachable Stages",
                    "Scene contains stages which cannot be reached from the start animation.",
                );
                has_warnings = true;
            }
        }
        if !do_save {
            return;
        }
        if let Some(scene) = self.package.get_scene_mut(scene_id) {
            scene.has_warnings = has_warnings;
        }
        self.status = "Scene stored".into();
    }

    pub(crate) fn clone_stage_in_scene(&mut self, scene_id: &NanoID, stage_id: &NanoID) {
        let Some(scene) = self.package.get_scene_mut(scene_id) else {
            return;
        };
        let Some(orig) = scene.get_stage(stage_id) else {
            return;
        };
        let mut copy = orig.clone();
        copy.id = NanoID::new_nanoid();
        let new_id = copy.id.clone();
        let (x, y) = scene
            .graph
            .get(stage_id)
            .map(|n| {
                (
                    n.x + constants::DEFAULT_NODE_ORIGIN_X,
                    n.y + constants::DEFAULT_NODE_ORIGIN_Y,
                )
            })
            .unwrap_or((
                constants::DEFAULT_NODE_ORIGIN_X,
                constants::DEFAULT_NODE_ORIGIN_Y,
            ));
        Self::graph_view(&mut self.graph_views, scene_id).push_undo(scene);
        scene.graph.insert(
            new_id.clone(),
            GraphNode {
                dest: Vec::new(),
                x,
                y,
            },
        );
        if let Some(source_node) = scene.graph.get_mut(stage_id) {
            if !source_node.dest.contains(&new_id) {
                source_node.dest.push(new_id.clone());
            }
        }
        scene.stages.push(copy);
        self.selected_stage = Some(new_id.clone());
        Self::graph_view(&mut self.graph_views, scene_id).selected = Some(new_id);
        self.mark_dirty();
    }

    pub(crate) fn clone_stage_to_scene(
        &mut self,
        ctx: &Context,
        stage_id: &NanoID,
        from_scene: &NanoID,
        to_scene: &NanoID,
    ) {
        let Some(stage) = self
            .package
            .get_scene(from_scene)
            .and_then(|s| s.get_stage(stage_id))
            .cloned()
        else {
            self.toasts.push(
                ctx,
                ToastKind::Error,
                "Clone failed",
                "The source stage no longer exists.",
            );
            return;
        };
        let target_name;
        {
            let Some(target) = self.package.get_scene_mut(to_scene) else {
                return;
            };
            if let Err(msg) = insert_stage_clone(target, stage) {
                self.toasts
                    .push(ctx, ToastKind::Error, "Clone failed", &msg);
                return;
            }
            target_name = target.name.clone();
        }
        self.mark_dirty();
        self.toasts.push(
            ctx,
            ToastKind::Success,
            "Stage cloned",
            &format!("Added to \"{target_name}\"."),
        );
    }

    /// Forget any half-finished "Clone to…" project selection (dropdown choice, loaded
    /// target pack, in-flight load).
    pub(crate) fn reset_clone_to_state(&mut self) {
        self.clone_to_pack = None;
        self.clone_to_loaded = None;
        self.clone_to_loading = None;
    }

    /// Start loading SLAL pack `idx` (from `slal_candidates`) in the background so its scenes
    /// can be listed as clone targets. The result is polled by the "Clone to…" dialog.
    pub(crate) fn start_clone_target_load(&mut self, idx: usize) {
        let Some((path, _)) = self.slal_candidates.get(idx).cloned() else {
            return;
        };
        self.clone_to_pack = Some(idx);
        self.clone_to_loaded = None;
        let (tx, rx) = std::sync::mpsc::channel();
        self.clone_to_loading = Some((idx, rx));
        std::thread::spawn(move || {
            let _ = tx.send(scene_builder_core::package::project::Package::import_slal_pack_enriched(
                path, None,
            ));
        });
    }

    /// Clone a stage into a scene of *another* pack (`pack_idx`, already loaded by
    /// [`Self::start_clone_target_load`]). That pack then becomes the working package (marked
    /// as modified), exactly as if it had been picked in the sidebar's pack switcher. The
    /// dialog only offers this while the current pack has no unsaved changes.
    pub(crate) fn clone_stage_to_other_pack(
        &mut self,
        ctx: &Context,
        stage_id: &NanoID,
        from_scene: &NanoID,
        pack_idx: usize,
        to_scene: &NanoID,
    ) {
        let Some((idx, mut pack)) = self.clone_to_loaded.take() else {
            return;
        };
        if idx != pack_idx {
            return;
        }
        let Some(stage) = self
            .package
            .get_scene(from_scene)
            .and_then(|s| s.get_stage(stage_id))
            .cloned()
        else {
            self.toasts.push(
                ctx,
                ToastKind::Error,
                "Clone failed",
                "The source stage no longer exists.",
            );
            return;
        };
        let target_name;
        {
            let Some(target) = pack.get_scene_mut(to_scene) else {
                return;
            };
            if let Err(msg) = insert_stage_clone(target, stage) {
                self.toasts
                    .push(ctx, ToastKind::Error, "Clone failed", &msg);
                self.clone_to_loaded = Some((idx, pack));
                return;
            }
            target_name = target.name.clone();
        }
        let pack_name = self
            .slal_candidates
            .get(idx)
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| pack.pack_name.clone());
        self.package = pack;
        self.slal_candidate_idx = idx;
        self.close_stage_editor();
        self.select_scene(to_scene.clone());
        self.mark_dirty();
        self.toasts.push(
            ctx,
            ToastKind::Success,
            "Stage cloned",
            &format!("Added to \"{target_name}\" in \"{pack_name}\", which is now open."),
        );
    }
}

/// Append a copy of `stage` (fresh id) to `target`, linking it after the scene's last stage.
/// Fails when the scene already has stages and expects a different number of positions.
fn insert_stage_clone(target: &mut Scene, stage: Stage) -> Result<(), String> {
    if !target.stages.is_empty() && target.positions.len() != stage.positions.len() {
        return Err(format!(
            "\"{}\" expects {} positions, the stage has {}.",
            target.name,
            target.positions.len(),
            stage.positions.len()
        ));
    }
    let mut copy = stage;
    copy.id = NanoID::new_nanoid();
    let idx = target.stages.len();
    let prev_last_id = target.stages.last().map(|s| s.id.clone());
    nodes_layout::ensure_graph_node(target, &copy.id, idx);
    if target.stages.is_empty() {
        target.root = copy.id.clone();
        target.positions = copy
            .positions
            .iter()
            .map(|p| p.extract_position_info())
            .collect();
    } else if let Some(prev_id) = prev_last_id {
        if let Some(node) = target.graph.get_mut(&prev_id) {
            if !node.dest.contains(&copy.id) {
                node.dest.push(copy.id.clone());
            }
        }
    }
    target.stages.push(copy);
    Ok(())
}
