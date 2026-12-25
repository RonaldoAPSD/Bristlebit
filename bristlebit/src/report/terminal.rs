// report/terminal.rs — writing to the terminal a program was started from.
//
// A released program for Windows is one without a console window. It has no output then,
// even if somebody starts it in a terminal, and would have to join that terminal's
// console. A program that has joined one is ended with it: by Ctrl+C, or when the
// terminal is closed, and an editor with unsaved work must not be. So it joins for as
// long as it takes to write a line, and leaves again.

use std::io::Write;

/// Writes a line there, if there is a terminal. Never fails: `eprintln!` ends the
/// program when it cannot write.
pub fn say(text: &str) {
    #[cfg(windows)]
    if !windows::has_output() {
        windows::say_to_parent(text);
        return;
    }
    let _ = writeln!(std::io::stderr(), "{text}");
}

#[cfg(windows)]
mod windows {
    use std::io::Write;

    const STD_ERROR: u32 = -12i32 as u32;
    const PARENT: u32 = u32::MAX;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(which: u32) -> isize;
        fn GetFileType(handle: isize) -> u32;
        fn AttachConsole(process: u32) -> i32;
        fn FreeConsole() -> i32;
    }

    /// Whether this program has an output of its own: a console, or a file or another
    /// program that its output was sent to.
    pub fn has_output() -> bool {
        // SAFETY: both only look, and take any number. An output that is none has the
        // type 0.
        unsafe { GetFileType(GetStdHandle(STD_ERROR)) != 0 }
    }

    pub fn say_to_parent(text: &str) {
        // SAFETY: the program has no console, so there is none that this could take away
        // from it, and the one it joins is left again below.
        if unsafe { AttachConsole(PARENT) } == 0 {
            return; // started with a double click
        }
        if let Ok(mut console) = std::fs::OpenOptions::new().write(true).open("CONOUT$") {
            let _ = writeln!(console, "{text}");
        }
        // SAFETY: as above.
        unsafe { FreeConsole() };
    }
}
