// editor/projects/system.rs — what the start screen asks of the system: its own
// window to pick a folder, its file manager, and its browser. All of it goes
// through `System`, so that a test can answer instead.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Answers with the folder that was picked, if one was.
type PickFolder = dyn FnMut(&str, &Path) -> Option<PathBuf>;
type Open = dyn FnMut(&Path) -> Result<(), String>;

pub struct System {
    /// A window to pick a folder, with this title and starting there.
    pub pick_folder: Box<PickFolder>,
    pub show_folder: Box<Open>,
    /// Opens a page of ours in the browser.
    pub open_page: Box<Open>,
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
    start(folder)
}

pub fn open_page(page: &Path) -> Result<(), String> {
    start(page)
}

fn start(path: &Path) -> Result<(), String> {
    command_for(path).spawn().map(|_| ()).map_err(|e| format!("no program opened it: {e}"))
}

/// What opens a folder in the file manager, and a file in the program it belongs to.
/// Not through `cmd`, which would take a `&` in the path for its own (R233).
fn command_for(path: &Path) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut command = Command::new("explorer");
        // In quotes, or a path would end at its first comma. No path has a quote in it.
        command.raw_arg(format!("\"{}\"", path.to_string_lossy().replace('/', "\\")));
        command
    }
    #[cfg(not(windows))]
    {
        let mut command = Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" });
        command.arg(path);
        command
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `cmd` takes a `&` in a path for the end of a command, and a `^` or a `%` for
    /// something of its own.
    #[test]
    fn r233_a_page_is_opened_without_cmd() {
        let page = Path::new("C:/Users/Tom&Jerry/50% off, now/first-project.html");
        let command = command_for(page);
        let program = command.get_program().to_string_lossy().to_lowercase();
        assert!(!program.contains("cmd"), "{program}");
        let args: Vec<_> = command.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args.len(), 1, "the page and nothing else: {args:?}");
        let path = args[0].trim_matches('"').replace('\\', "/");
        assert_eq!(path, "C:/Users/Tom&Jerry/50% off, now/first-project.html");
        // `explorer` ends a path at a comma, unless it is in quotes.
        assert!(!cfg!(windows) || args[0].starts_with('"'), "{args:?}");
    }
}
