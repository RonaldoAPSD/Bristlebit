// editor/ui/panels/mod.rs — the Inspector of the map, made of the UI kit, and the
// picture that follows the mouse while a file is dragged. The other panels are
// drawn in impl_render/ (lists.rs, bottom.rs).

mod file_browser;
mod inspector;

pub use file_browser::*;
pub use inspector::*;
