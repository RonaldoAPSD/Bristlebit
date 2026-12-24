// editor/ui/panels/mod.rs — the parts of the editor that still have the old look,
// in points, until step 1-17: text boxes, questions, and the big dialogs. The
// Inspector is here too, made of the UI kit. The other panels are drawn in
// impl_render/ (lists.rs, bottom.rs).

mod chrome;
mod clip_editor_panel;
mod file_browser;
mod importer_panel;
mod inspector;
mod modals;
mod project_settings_panel;
mod question;

pub use chrome::*;
pub use clip_editor_panel::*;
pub use file_browser::*;
pub use importer_panel::*;
pub use inspector::*;
pub use modals::*;
pub use project_settings_panel::*;
pub use question::*;
