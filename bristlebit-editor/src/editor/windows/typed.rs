// editor/windows/typed.rs — what is done with the name or the size that was typed
// in a window.

use super::super::commands::Command;
use super::super::project_settings::scene_template;
use super::super::projects::names::is_a_path_inside;
use super::super::questions::NameAction;
use super::super::{EditorMode, EditorState, TextInputPurpose};
use super::Prompt;
use bristlebit_sim::layers::MAX_LAYERS;

/// `solid, enemy bullet` as names, each one once. Commas or spaces between them: a
/// layer's name never has a space in it.
fn layer_names(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for name in text.split([',', ' ']).filter(|n| !n.is_empty()) {
        if !names.iter().any(|n| n == name) && names.len() < MAX_LAYERS {
            names.push(name.to_string());
        }
    }
    names
}

impl EditorState {
    /// Why the name cannot be used, for those where that is known before trying.
    fn why_not(&self, p: &Prompt) -> Option<String> {
        let name = p.text.trim();
        match p.purpose {
            TextInputPurpose::NewSceneName => {
                let name = name.trim_end_matches(".rhai");
                let good = |c: char| c.is_alphanumeric() || c == '_';
                (name.is_empty() || !name.chars().all(good))
                    .then(|| "Only letters, digits and _ can be used.".to_string())
                    .or_else(|| self.is_file_there(&format!("scenes/{name}.rhai")))
            }
            // R236: none of these leads out of the project.
            TextInputPurpose::LevelName
            | TextInputPurpose::SaveAs
            | TextInputPurpose::NewLevelName => self.why_no_level(plain(name)),
            TextInputPurpose::NewScriptName if !is_a_path_inside(name) => {
                Some(format!("A script cannot be called {name}."))
            }
            TextInputPurpose::NewScriptName => self.is_file_there(&script_file(name)),
            TextInputPurpose::NewFolderName => self.why_no_folder(name),
            _ => None,
        }
    }

    fn is_file_there(&self, inside: &str) -> Option<String> {
        let path = std::path::Path::new(self.project_folder.as_deref()?).join(inside);
        path.exists().then(|| format!("There is already a file called {inside}."))
    }

    /// The amber button of a window that asks for something.
    pub(super) fn use_typed(&mut self, mut p: Prompt) {
        if let Some(why) = self.why_not(&p) {
            p.problem = Some(why);
            p.is_new = true; // the keyboard goes back to the field
            self.mode = EditorMode::Prompt(p);
            return;
        }
        let Prompt { purpose, text, size, back, .. } = p;
        self.mode = *back;
        let name = text.trim().to_string();
        match purpose {
            // These three put a level under a name, which may be in use: see
            // documents/naming.rs.
            TextInputPurpose::LevelName => {
                self.request_level_name(NameAction::RenameLevel, plain(&name).to_string())
            }
            TextInputPurpose::SaveAs => {
                self.request_level_name(NameAction::SaveAs, plain(&name).to_string())
            }
            TextInputPurpose::NewLevelName => self.request_level_name(
                NameAction::NewLevel { w: size.0, h: size.1 },
                plain(&name).to_string(),
            ),
            TextInputPurpose::ResizeLevel => self.resize_level(size.0, size.1),
            // Step 9.5-5: a collider's layer or mask name that isn't in this list
            // resolves to no bit at all, so masks can't filter by it — a level
            // whose scripts spawn "enemy"/"bullet" colliders lists them here.
            TextInputPurpose::CollisionLayers => {
                let after = layer_names(&text);
                let before = self.level.grid.collision_layers.clone();
                if after != before {
                    self.level.change(Command::UpdateCollisionLayers { before, after });
                }
            }
            // Step 9-6: `create_project_file` makes the folders a name like
            // `scripts/ai.rhai` needs.
            TextInputPurpose::NewScriptName => self.create_project_file(&script_file(&name), ""),
            TextInputPurpose::NewSceneName => {
                let name = name.trim_end_matches(".rhai");
                let file = format!("scenes/{name}.rhai");
                self.create_project_file(&file, &scene_template(name));
            }
            TextInputPurpose::NewFolderName => self.make_folder(&name),
            TextInputPurpose::NewGroupName => {
                let n = self.palette.selected;
                if let Some(tile) = self.palette.tiles.get_mut(n) {
                    tile.group = name;
                }
            }
            TextInputPurpose::SpawnNameAt { gx, gy } => self.add_spawn_at(&name, gx, gy),
            TextInputPurpose::NamedSpawn => {
                self.mode = EditorMode::PlaceSpawn(name);
                self.say("Click on grid to place named spawn. Esc to cancel.");
            }
        }
    }

    fn resize_level(&mut self, w: usize, h: usize) {
        let grid = &self.level.grid;
        if (grid.width, grid.height) == (w, h) {
            return;
        }
        let gone = grid.outside_of(w, h);
        let counted = |n: usize, what: &str| match n {
            0 => None,
            1 => Some(format!("1 {what}")),
            n => Some(format!("{n} {what}s")),
        };
        let gone: Vec<String> =
            [counted(gone.objects.len(), "object"), counted(gone.spawns.len(), "spawn")]
                .into_iter()
                .flatten()
                .collect();
        let resize = Command::resize(grid, (w, h));
        self.level.change(resize);
        self.clamp_scroll();
        self.say(match gone.is_empty() {
            true => format!("Resized to {w}×{h}"),
            false => format!(
                "Resized to {w}×{h}. That removed {}. Ctrl+Z brings back what is gone.",
                gone.join(" and ")
            ),
        });
    }
}

/// The name of a level, also when its file's ending was typed as well.
fn plain(name: &str) -> &str {
    name.strip_suffix(".level").unwrap_or(name)
}

/// `scripts/ai` as the file it means.
fn script_file(name: &str) -> String {
    if name.ends_with(".rhai") {
        name.to_string()
    } else {
        format!("{name}.rhai")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r226_layer_names_are_taken_apart_once_each_and_never_too_many() {
        assert_eq!(layer_names(" solid, enemy pbullet,enemy,  "), ["solid", "enemy", "pbullet"]);
        assert!(layer_names(" , ,").is_empty());
        // R226: one more than the engine knows could be typed, and did nothing.
        let many: Vec<String> = (0..40).map(|n| format!("l{n}")).collect();
        assert_eq!(layer_names(&many.join(",")).len(), MAX_LAYERS);
    }
}
