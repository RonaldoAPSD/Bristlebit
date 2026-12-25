// report.rs — what the engine has to say to whoever looks for it: a picture that cannot
// be loaded, a script that stopped, a crash.
//
// It used to be printed only. Since step 1-21 a released program opens no window for
// that, so it goes in a small file as well (`keep_in`), and still to the terminal that
// the program was started from, if there is one (terminal.rs).

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

mod terminal;

/// No more than this is written in one run. Something that goes wrong in every frame
/// must not fill a disk.
const MOST: usize = 200_000;

/// The file of this run.
#[derive(Default)]
struct Report {
    /// Where it may be, the best place first.
    places: Vec<PathBuf>,
    open: Option<(File, PathBuf)>,
    written: usize,
    last_crash: Option<String>,
}

static REPORT: Mutex<Option<Report>> = Mutex::new(None);

fn report() -> MutexGuard<'static, Option<Report>> {
    // A crash while it was being written to is no reason to say nothing more.
    REPORT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// From now on everything is also written in the first of `places` that can be written
/// to. The file begins anew in each run, and is made when there is something to say.
pub fn keep_in(places: Vec<PathBuf>) {
    *report() = Some(Report { places, ..Report::default() });
}

/// Says something to whoever looks for it.
pub fn note(text: &str) {
    terminal::say(text);
    if let Some(report) = report().as_mut() {
        report.write(text);
    }
}

/// The file, if anything has been written in this run.
pub fn file() -> Option<PathBuf> {
    report().as_ref()?.open.as_ref().map(|(_, path)| path.clone())
}

/// Notes a crash as well. Its own words would go to a terminal that is not there.
pub fn note_crashes() {
    std::panic::set_hook(Box::new(|crash| {
        let what = crash.payload();
        let what = what
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| what.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "for a reason unknown".to_string());
        let place = crash.location().map(|at| format!(" ({at})")).unwrap_or_default();
        let text = format!("Crashed: {what}{place}");
        note(&text);
        if let Some(report) = report().as_mut() {
            report.last_crash = Some(text);
        }
    }));
}

/// Runs a program. If it crashes, `Err` says why.
pub fn or_crash<T>(run: impl FnOnce() -> T) -> Result<T, String> {
    // Nothing of it is used afterwards but the message.
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).map_err(|_| {
        let last = report().as_mut().and_then(|report| report.last_crash.take());
        last.unwrap_or_else(|| "It crashed.".to_string())
    })
}

impl Report {
    fn write(&mut self, text: &str) {
        if self.open.is_none() {
            let opened = self.places.iter().find_map(|path| Some((start(path)?, path.clone())));
            let Some((mut file, path)) = opened else { return };
            let head =
                format!("Bristlebit {} on {}", env!("CARGO_PKG_VERSION"), std::env::consts::OS);
            let _ = writeln!(file, "{head}\n");
            self.open = Some((file, path));
        }
        let Some((file, _)) = self.open.as_mut() else { return };
        if self.written >= MOST {
            return;
        }
        self.written += text.len() + 1;
        let _ = writeln!(file, "{text}");
        if self.written >= MOST {
            let _ = writeln!(file, "There was more, which is not written here.");
        }
    }
}

/// An empty file at `path`.
fn start(path: &Path) -> Option<File> {
    std::fs::create_dir_all(path.parent()?).ok()?;
    File::create(path).ok()?;
    // Each line goes to the end, also when a second program writes in the same file.
    OpenOptions::new().append(true).open(path).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bristlebit-report-{}", std::process::id()));
        let dir = dir.join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_file_is_made_when_there_is_something_to_say_and_begins_anew_each_time() {
        let dir = folder("anew");
        let path = dir.join("settings/problems.log");
        for run in ["first", "second"] {
            let mut report = Report { places: vec![path.clone()], ..Report::default() };
            assert_eq!(path.exists(), run == "second", "nothing to say yet");
            report.write(run);
            report.write("more");
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.starts_with("Bristlebit ") && text.ends_with(&format!("{run}\nmore\n")));
        }
        assert!(!std::fs::read_to_string(&path).unwrap().contains("first"));
    }

    #[test]
    fn a_place_that_cannot_be_written_to_is_passed_over() {
        let dir = folder("place");
        std::fs::write(dir.join("a file"), "").unwrap();
        let places = vec![dir.join("a file/problems.log"), dir.join("problems.log")];
        let mut report = Report { places, ..Report::default() };
        report.write("hello");
        assert_eq!(report.open.unwrap().1, dir.join("problems.log"));
        // Nowhere at all: it is not worth more than that.
        Report { places: vec![dir.join("a file/b/c")], ..Report::default() }.write("hello");
    }

    #[test]
    fn something_that_goes_wrong_in_every_frame_does_not_fill_the_disk() {
        let path = folder("much").join("problems.log");
        let mut report = Report { places: vec![path.clone()], ..Report::default() };
        for _ in 0..5_000 {
            report.write(&"x".repeat(99));
        }
        let long = std::fs::metadata(&path).unwrap().len() as usize;
        assert!((MOST..MOST + 200).contains(&long), "{long}");
        assert!(std::fs::read_to_string(&path).unwrap().ends_with("not written here.\n"));
    }

    #[test]
    fn a_crash_is_handed_over_and_ends_nothing() {
        assert_eq!(or_crash(|| 5), Ok(5));
        assert!(or_crash(|| panic!("on purpose, in a test")).is_err());
    }
}
