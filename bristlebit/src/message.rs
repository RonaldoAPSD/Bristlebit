// message.rs — saying something in a window of the system, for when the engine has
// none of its own or cannot draw in it. Somebody who starts a program with a double
// click never sees what it prints.

/// Shows an error and waits until it is closed. It is noted too (report.rs), for a
/// computer that cannot show such a window.
pub fn show_error(title: &str, text: &str) {
    crate::report::note(&format!("{title}: {text}"));
    rfd::MessageDialog::new()
        .set_title(title)
        .set_description(text)
        .set_level(rfd::MessageLevel::Error)
        .show();
}
