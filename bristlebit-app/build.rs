// build.rs — runs before the program is compiled, and puts the hedgehog
// inside `bristlebit.exe`, where Windows Explorer and shortcuts look for it.
// The picture on the open window is separate: see `WINDOW_ICONS` in main.rs.
//
// Export Game copies this whole program, so an exported game's `.exe` shows
// the hedgehog too, until step 1-12 gives games a player of their own.

fn main() {
    // Without these lines Cargo would re-run this on every change to the crate.
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../branding/icon/bristlebit.ico");

    // `cfg(windows)` here means the computer doing the building, which is
    // also the only place Cargo.toml asks for `winresource`.
    #[cfg(windows)]
    {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon("../branding/icon/bristlebit.ico")
            // Otherwise Task Manager would list it as "bristlebit-app".
            .set("ProductName", "Bristlebit")
            .set("FileDescription", "Bristlebit");
        // A missing icon is not worth refusing to build the engine over.
        if let Err(e) = resource.compile() {
            println!("cargo:warning=bristlebit.exe has no icon: {e}");
        }
    }
}
