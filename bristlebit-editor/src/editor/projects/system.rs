// editor/projects/system.rs — what the start screen asks of the system: its own
// window to pick a folder, its file manager, and its browser. All of it goes
// through `System`, so that a test can answer instead.

use std::path::{Path, PathBuf};
use std::process::Command;

pub struct System {
    /// A window to pick a folder, with this title and starting there.
    pub pick_folder: Box<dyn FnMut(&str, &Path) -> Option<PathBuf>>,
    pub show_folder: Box<dyn FnMut(&Path) -> Result<(), String>>,
    /// Opens a page of ours in the browser.
    pub open_page: Box<dyn FnMut(&Path) -> Result<(), String>>,
}

impl System {
    /// The real one. Only `bristlebit-app` asks for it.
    pub fn real() -> Self {
        System {
            pick_folder: Box::new(|title, start| {
                // It opens at the nearest folder that exists.
                let start = start.ancestors().find(|dir| dir.is_dir());
                let window = rfd::FileDialog::new().set_title(title);
                match start {
                    Some(start) => window.set_directory(start),
                    None => window,
                }
                .pick_folder()
            }),
            show_folder: Box::new(show_folder),
            open_page: Box::new(open_page),
        }
    }

    /// One that does nothing, for tests to fill in.
    pub fn none() -> Self {
        System {
            pick_folder: Box::new(|_, _| None),
            show_folder: Box::new(|_| Ok(())),
            open_page: Box::new(|_| Ok(())),
        }
    }
}

fn show_folder(folder: &Path) -> Result<(), String> {
    if !folder.is_dir() {
        return Err("the folder is not there".to_string());
    }
    let mut command = if cfg!(target_os = "windows") {
        // Not through `cmd`, which would take a `&` in a name for its own.
        let mut c = Command::new("explorer");
        c.arg(folder.to_string_lossy().replace('/', "\\"));
        c
    } else {
        let mut c = Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" });
        c.arg(folder);
        c
    };
    command.spawn().map(|_| ()).map_err(|e| format!("no program opened it: {e}"))
}

pub fn open_page(page: &Path) -> Result<(), String> {
    let mut command = if cfg!(target_os = "windows") {
        // The first text after `start` in quotes is a window title.
        let mut c = Command::new("cmd");
        c.args(["/C", "start", ""]);
        c
    } else if cfg!(target_os = "macos") {
        Command::new("open")
    } else {
        Command::new("xdg-open")
    };
    command.arg(page).spawn().map(|_| ()).map_err(|e| format!("no program opened it: {e}"))
}
