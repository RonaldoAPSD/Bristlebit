// tests/editor_clip_names.rs — what clips are called on their page (step 1-17): the
// name of one that has a file, names that are taken, and Duplicate, which gives a
// free one. The rest of the page is in `editor_clips.rs`.

mod common;

use bristlebit::input::Key;
use bristlebit_editor::editor::clip_editor::ClipField;
use bristlebit_editor::editor::pages::PageId;
use bristlebit_editor::editor::panel::PanelId;
use bristlebit_editor::editor::ui::{ToolbarAction, WidgetId};
use bristlebit_editor::editor::EditorMode;
use common::clips::*;
use common::{middle_of, press, EditorHarness};

/// Under a new name a saved clip became a second one, and what played the first
/// went on doing so.
#[test]
fn a_clip_that_has_a_file_keeps_its_name() {
    let dir = with_clip("name", "walk", "fx", "a b");
    let mut h = open_clips(&dir);
    let name = WidgetId::ClipField(ClipField::Name);
    assert_eq!(h.state.clip().content.name, "walk", "the first one is shown");
    assert!(!is_shown(&h, name), "its name is not typed");

    press(&mut h, WidgetId::ClipNew);
    assert!(is_shown(&h, name));
    click_cell(&mut h, 2);
    enter(&mut h, ClipField::Name, "spin");
    click_cell(&mut h, 0);
    press(&mut h, WidgetId::ClipSave);
    assert!(!is_shown(&h, name), "it has a file now");
    // Undo does not go back to the name it had before, either.
    for _ in 0..4 {
        h.ctrl(Key::Z);
    }
    assert_eq!((h.state.clip().content.name.as_str(), frames(&h).as_str()), ("spin", ""));
    h.ctrl(Key::Y);
    h.ctrl(Key::S);
    assert_eq!(clips_on_disk(&dir), ["spin.ron", "walk.ron"]);
    assert_eq!(on_disk(&dir, "spin").frames, ["c"]);
}

/// Right-click a line of the list, and the one line of its menu.
fn duplicate(h: &mut EditorHarness, row: usize) {
    let (x, y) = middle_of(h, WidgetId::ClipListRow(row));
    h.right_click(x, y);
    h.frame();
    let menu = h.state.context_menu().expect("it has a menu");
    assert_eq!(menu.items.iter().map(|(name, _)| *name).collect::<Vec<_>>(), ["Duplicate"]);
    press(h, WidgetId::ContextMenuRow(0));
    h.frame(); // the field opens
}

#[test]
fn a_duplicate_is_the_clip_as_it_is_on_the_screen_and_writes_nothing() {
    let dir = with_clip("duplicate", "walk", "town", "post lamp");
    write_clip(&dir, "other", "fx", "a");
    let file = |name: &str| std::fs::read(dir.join(format!("assets/clips/{name}.ron"))).unwrap();
    let before = (file("walk"), file("other"));
    let mut h = open_clips(&dir);
    press(&mut h, WidgetId::ClipListRow(1));
    assert_eq!(h.state.clip().content.name, "walk");
    // Changed in every way, and the last number is still being typed.
    click_cell(&mut h, 1);
    press(&mut h, WidgetId::ClipLoop);
    press(&mut h, WidgetId::ClipField(ClipField::Speed));
    h.type_text("12.5");
    duplicate(&mut h, 1);

    let copy = h.state.clip().content.clone();
    assert_eq!((copy.name.as_str(), copy.tileset.as_deref()), ("walk_2", Some("town")));
    assert_eq!((copy.frames.join(" ").as_str(), copy.fps), ("post lamp lamp", 12.5));
    assert!(!copy.looping);
    assert!(h.state.clip().disk.is_none());
    assert_eq!(h.state.undo_len(), 0, "the steps are the other one's");
    assert_eq!(h.state.unsaved_labels(), ["walk clip", "walk_2 clip"]);
    assert_eq!(clips_on_disk(&dir), ["other.ron", "walk.ron"]);
    assert_eq!((file("walk"), file("other")), before);

    // The name can be typed at once, over the one it got.
    assert!(h.state.kit().takes_text());
    h.type_text("run");
    h.key(Key::Enter);
    h.frame();
    assert_eq!(h.state.clip().content.name, "run");

    // Changes to it are not the other one's, which has its own steps.
    press(&mut h, WidgetId::ClipFrame(0));
    h.key(Key::Delete);
    assert_eq!(frames(&h), "lamp lamp");
    press(&mut h, WidgetId::ClipListRow(2));
    let walk = h.state.clip().content.clone();
    assert_eq!((walk.name.as_str(), walk.frames.join(" ").as_str()), ("walk", "post lamp lamp"));
    assert_eq!(h.state.undo_len(), 3);

    // Saving writes the copy, and only that.
    press(&mut h, WidgetId::ClipListRow(0));
    press(&mut h, WidgetId::ClipSave);
    assert_eq!(clips_on_disk(&dir), ["other.ron", "run.ron", "walk.ron"]);
    let run = on_disk(&dir, "run");
    assert_eq!((run.frames.join(" ").as_str(), run.fps, run.looping), ("lamp lamp", 12.5, false));
    assert_eq!((file("walk"), file("other")), before);
}

#[test]
fn duplicating_twice_makes_two_clips_with_names_of_their_own() {
    let dir = with_clip("twice", "walk", "fx", "a b");
    // This name is taken by a file that holds no clip.
    std::fs::write(dir.join("assets/clips/walk_2.ron"), "nonsense").unwrap();
    let mut h = open_clips(&dir);
    duplicate(&mut h, 0);
    assert_eq!(h.state.clip().content.name, "walk_3");
    // Again at once, while its name has the keyboard. New ones stand first.
    duplicate(&mut h, 1);
    assert_eq!(h.state.clip().content.name, "walk_4");
    h.type_text("run");
    h.key(Key::Enter);
    h.frame();
    assert_eq!(h.state.unsaved_labels(), ["walk_3 clip", "run clip"]);
    // Nobody touched the first one, and it is kept all the same: also on the map.
    h.key(Key::Escape);
    h.key(Key::Escape);
    h.frame();
    assert_eq!(h.state.page(), PageId::Map);
    assert_eq!(h.state.unsaved_labels(), ["walk_3 clip", "run clip"]);
    pick(&mut h, ToolbarAction::OpenClipEditor);
    press(&mut h, WidgetId::ClipListRow(0));
    assert_eq!((h.state.clip().content.name.as_str(), frames(&h).as_str()), ("walk_3", "a b"));
    assert_eq!(clips_on_disk(&dir), ["walk.ron", "walk_2.ron"]);
}

/// One that is in the list and not open: its file is what is copied.
#[test]
fn a_clip_that_is_not_open_can_be_duplicated() {
    let dir = with_clip("closed", "idle", "fx", "a");
    write_clip(&dir, "walk", "town", "gate post");
    let mut h = open_clips(&dir);
    assert_eq!(h.state.clip().content.name, "idle");
    // The Inspector is where the name is typed, so it comes back.
    press(&mut h, WidgetId::CloseBtn(PanelId::Inspector));
    duplicate(&mut h, 1);
    let copy = &h.state.clip().content;
    assert_eq!((copy.name.as_str(), copy.tileset.as_deref()), ("walk_2", Some("town")));
    assert_eq!((copy.frames.join(" ").as_str(), copy.fps, copy.looping), ("gate post", 8.0, true));
    h.frame();
    h.type_text("run");
    h.key(Key::Enter);
    h.frame();
    assert_eq!(h.state.unsaved_labels(), ["run clip"]);
}

/// "That name is taken", answered with Rename: the next letters go in the name.
#[test]
fn a_taken_name_can_be_typed_again_at_once() {
    let dir = with_clip("taken", "walk", "fx", "a b");
    let mut h = open_clips(&dir);
    press(&mut h, WidgetId::ClipNew);
    click_cell(&mut h, 2);
    enter(&mut h, ClipField::Name, "walk");
    press(&mut h, WidgetId::ClipSave);
    assert!(matches!(h.state.mode(), EditorMode::Question(_)), "it asks");
    press(&mut h, WidgetId::WindowButton(1));
    h.frame(); // the window is gone, and the field opens
    h.type_text("run");
    h.key(Key::Enter);
    h.frame();
    press(&mut h, WidgetId::ClipSave);
    assert_eq!(clips_on_disk(&dir), ["run.ron", "walk.ron"]);
    assert_eq!(on_disk(&dir, "walk").frames, ["a", "b"], "the other one is untouched");
}

#[test]
fn new_clips_that_are_not_saved_do_not_share_a_name() {
    let dir = project("new");
    let mut h = open_clips(&dir);
    click_cell(&mut h, 0);
    press(&mut h, WidgetId::ClipNew);
    click_cell(&mut h, 1);
    assert_eq!(h.state.unsaved_labels(), ["new_clip clip", "new_clip_2 clip"]);
    // One that nobody touched is not kept.
    press(&mut h, WidgetId::ClipNew);
    assert!(is_shown(&h, WidgetId::ClipListRow(2)));
    press(&mut h, WidgetId::ClipListRow(0));
    assert_eq!(frames(&h), "a");
    assert!(!is_shown(&h, WidgetId::ClipListRow(2)));
}
