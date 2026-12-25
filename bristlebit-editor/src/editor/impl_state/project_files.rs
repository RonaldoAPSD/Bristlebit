// editor/impl_state/project_files.rs — listing the File Browser's current
// folder.
//
// Moved here from impl_state/mod.rs unchanged at Step 8-4 (docs/bristlebit-
// master-plan.md §5.7), whose own additions — asset rows and their image
// thumbnails — would otherwise have pushed that file past CLAUDE.md's
// 750-line limit.

use super::super::assets::{self, AssetRef};
use super::super::EditorState;

/// How many messages the Console keeps.
const CONSOLE_KEEPS: usize = 1000;

impl EditorState {
    /// What opening line `n` of the Files panel does. A picture has nothing to
    /// open: it is dragged from there.
    pub(in crate::editor) fn open_file(&mut self, n: usize) {
        let Some(raw) = self.file_browser_files.get(n).cloned() else { return };
        self.file_browser_cursor = n;
        let folder = match (raw.contains("[UP]"), raw.strip_prefix("/ ")) {
            (true, _) => {
                let parent = std::path::Path::new(&self.current_folder).parent();
                Some(parent.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default())
            }
            (false, Some(name)) => Some(self.in_folder(name.trim())),
            _ => None,
        };
        self.went_up = raw.contains("[UP]");
        if let Some(folder) = folder {
            self.current_folder = if folder.is_empty() { ".".to_string() } else { folder };
            self.file_browser_cursor = 0;
            self.refresh_project_files();
            return;
        }
        match assets::classify(&self.current_folder, &raw) {
            Some(AssetRef::Tileset(name)) => return self.show_tileset(&name),
            Some(AssetRef::Clip(name)) => return self.show_clip(&name),
            _ => {}
        }
        let name = raw.get(3..).unwrap_or_default().trim();
        let path = self.in_folder(name);
        if name.ends_with(".rhai") {
            self.open_script(&path);
        } else if name.ends_with(".level") {
            if let Some(root) = &self.project_folder {
                self.open_level(&format!("{root}/{path}"));
            }
        }
    }

    /// `name` in the folder the Files panel shows, as the project names it.
    pub(in crate::editor) fn in_folder(&self, name: &str) -> String {
        if self.current_folder == "." {
            name.to_string()
        } else {
            format!("{}/{name}", self.current_folder)
        }
    }

    /// The user was in another program and comes back. Whatever that did to the files of
    /// the project shows at once: a new folder (R261), and a changed file in which
    /// nothing was changed here.
    pub(in crate::editor) fn look_outside(&mut self) {
        self.refresh_project_files();
        for id in self.documents() {
            self.refresh_doc(id);
        }
    }

    /// Keeps the newest messages. After every step, because many places add one.
    pub(in crate::editor) fn trim_console(&mut self) {
        let too_many = self.console_log.len().saturating_sub(CONSOLE_KEEPS);
        self.console_log.drain(..too_many);
    }

    pub(in crate::editor) fn refresh_project_files(&mut self) {
        // For the Inspector's lists of levels and scripts.
        let root = self.project_folder.clone();
        let found = root.map(|root| files_below(std::path::Path::new(&root))).unwrap_or_default();
        let ending = |e: &str| found.iter().filter(|f| f.ends_with(e)).cloned().collect();
        self.project_levels = ending(".level");
        self.project_scripts = ending(".rhai");
        self.note_script_files();
        if let Some(ref root) = self.project_folder {
            let mut files = Vec::new();
            let current_path = if self.current_folder == "." {
                std::path::PathBuf::from(root)
            } else {
                std::path::Path::new(root).join(&self.current_folder)
            };

            // Add ".." if not at root
            if self.current_folder != "." {
                files.push(".. [UP]".to_string());
            }

            if let Ok(entries) = std::fs::read_dir(&current_path) {
                let mut dirs = Vec::new();
                let mut other = Vec::new();

                for entry in entries.flatten() {
                    let path = entry.path();
                    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();

                    if path.is_dir() {
                        dirs.push(format!("/ {} ", name));
                    } else if name.ends_with(".level") {
                        other.push(format!("[] {} ", name));
                    } else if name.ends_with(".rhai") {
                        other.push(format!("{{}} {} ", name));
                    } else if name == "project.ron" || name.ends_with(".palette.ron") {
                        other.push(format!(":: {} ", name));
                    } else if let Some(prefix) =
                        super::super::assets::asset_prefix(&self.current_folder, &name)
                    {
                        // Step 8-4: images anywhere, tileset/clip `.ron`s in
                        // their asset folders — see `editor/assets.rs`.
                        other.push(format!("{prefix}{name} "));
                    }
                }

                dirs.sort();
                other.sort();
                files.extend(dirs);
                files.extend(other);
            }

            // Folders have no key: they are never open.
            self.file_browser_keys = files
                .iter()
                .map(|row| match row.get(3..).map(str::trim) {
                    Some(name) if !row.starts_with("/ ") && !row.contains("[UP]") => {
                        bristlebit::files::file_key(current_path.join(name))
                    }
                    _ => String::new(),
                })
                .collect();
            self.file_browser_files = files;
            // Step 8-4: this folder's image thumbnails, loaded here so the
            // File Browser never reads the disk while drawing. Rebuilt from
            // scratch each refresh — a folder's handful of images is cheap,
            // and an image re-saved outside the editor shows up current.
            self.file_thumbs.clear();
            for raw in &self.file_browser_files {
                if let Some(super::super::assets::AssetRef::Image(rel)) =
                    super::super::assets::classify(&self.current_folder, raw)
                {
                    if let Ok(tex) =
                        bristlebit::renderer::Texture::load(std::path::Path::new(root).join(&rel))
                    {
                        self.file_thumbs.insert(rel, tex);
                    }
                }
            }
            // Clamp cursor
            if self.file_browser_cursor >= self.file_browser_files.len() {
                self.file_browser_cursor = self.file_browser_files.len().saturating_sub(1);
            }
        }
    }
}

/// The levels and scripts of a project, as its files name them: from its
/// folder down, with `/` between the names. Sorted.
fn files_below(root: &std::path::Path) -> Vec<String> {
    /// Deeper than any project goes. A link back up would never end.
    const DEPTH: usize = 5;
    fn look(folder: &std::path::Path, inside: &str, depth: usize, found: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(folder) else { return };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = format!("{inside}{name}");
            if entry.path().is_dir() {
                if depth < DEPTH && !name.starts_with('.') && name != "target" {
                    look(&entry.path(), &format!("{path}/"), depth + 1, found);
                }
            } else if name.ends_with(".level") || name.ends_with(".rhai") {
                found.push(path);
            }
        }
    }
    let mut found = Vec::new();
    look(root, "", 0, &mut found);
    found.sort();
    found
}
