// kit/mod.rs — the parts screens are made of, for the editor and for games.
//
//     ui.section("Body", "", true, |ui| {
//         ui.checkbox("Solid", &mut tile.solid);
//         if ui.primary("Open events") { open_events(tile); }
//     });
//
// One call places a part, draws it, and says what the player did to it. They
// look like docs/ui/04-ui-kit.png, and `cargo run --example ui_kit` shows every
// one of them.
//
// A frame goes like this. The host owns a `KitState` and:
//
//   1. in each step, gathers what was pressed: `state.waiting.gather(...)`;
//   2. while drawing, calls `state.begin`, makes a `Ui` for each area it wants
//      parts in, and calls `state.finish`, which draws what lies on top. With
//      several areas that can cover each other, `state.zone` before each one.
//
// Which part has the mouse is decided while drawing, so the picture and what
// can be pressed are always the same. A press on one part can change one that
// was drawn before it, so a frame may be one behind: draw two more after the
// last press before stopping (`Engine::run` does).
//
//   style.rs       sizes and colours
//   input.rs       what was pressed since the last frame
//   state.rs       what is remembered: the keyboard, folding, scrolling
//   ui.rs          places, drawing, the mouse and the keyboard
//   panels.rs      panels, sections, forms, scrolling, splitting
//   controls.rs    buttons, ticks, tabs, the slider
//   fields.rs      typing: text, numbers, a character, a search
//   text_edit.rs   a cursor and a selection
//   data.rs        text, lists, trees, tables, pictures, cards
//   tree.rs        rows in branches that fold
//   log.rs         messages, the newest at the bottom
//   colour.rs      picking a colour or a character
//   overlay.rs     dropdowns, menus, windows, help, messages

mod colour;
mod controls;
mod data;
mod fields;
mod input;
mod log;
mod overlay;
mod panels;
mod state;
pub mod style;
mod text_edit;
mod tree;
mod ui;

pub use colour::Hsv;
pub use controls::Look;
pub use data::{Column, Grid, Icon, Picture, Row, PICTURE_ROW};
pub use fields::tidy;
pub use input::{KeyPress, KitInput, KitKey};
pub use log::LogLine;
pub use overlay::{Item, Mark, News};
pub use panels::{Side, Title};
pub use state::{Id, KitState};
pub use style::Style;
pub use text_edit::{Edited, TextEdit};
pub use tree::{TreeAnswer, TreeRow};
pub use ui::{Response, Ui};

#[cfg(test)]
mod tests;
