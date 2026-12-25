// editor/projects/mod.rs — projects as the start screen sees them: which there
// are, what is in each, and making a new one. The screens themselves are in `start_screen`.
//
//   recent.rs    the list of recent projects, kept with the user's settings
//   places.rs    where projects go, and where the demos and guides are
//   names.rs     the folder a project gets for its name
//   nesting.rs   no project inside another one
//   making.rs    making a project, or a copy of a demo, and undoing half of one
//   about.rs     what the start screen says about a project
//   picture.rs   a small picture of a level, or of a demo
//   opening.rs   opening one, on the right level
//   dates.rs     "today, 14:20"
//
// Tests never touch the user's own folders. What asks the system for them is in
// `Places::of_this_computer`, `RecentStore::user` and `system.rs`, and only
// `bristlebit-app` uses those.

pub mod about;
pub mod dates;
pub mod making;
pub mod names;
pub mod nesting;
pub mod opening;
pub mod picture;
pub mod places;
pub mod recent;
pub mod system;

/// A path the way the editor writes them: with `/` on every system.
pub fn slashes(path: impl AsRef<std::path::Path>) -> String {
    let text = path.as_ref().to_string_lossy().replace('\\', "/");
    // What Windows puts in front of a path it has looked up itself.
    text.strip_prefix("//?/").map(str::to_string).unwrap_or(text)
}

#[cfg(test)]
fn test_folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join(format!("projects_{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
