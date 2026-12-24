// editor/clip_editor.rs — an open animation clip: its frames in their order, how
// fast they play, and the preview that plays them. A document (documents/mod.rs),
// several of which can be open at once.
//
// This is the pure part: no drawing, no files, no `EditorState`. The page is
// impl_render/clip_page.rs and clip_inspector.rs, and impl_state/clip_edit.rs
// opens and saves.
//
// A frame is the NAME of a picture of a tileset, and all frames of a clip are from
// the same one. A name may be there twice, which holds that picture for longer. It
// may also be the name of a picture that is gone. Such a frame stays where it is:
// to leave it out would change the clip without a word.

use super::documents::{DiskCopy, Watched};
use super::sprites::SpriteAssets;
use bristlebit_sim::clip_asset::{ClipData, MAX_FPS};
use bristlebit_sim::tileset::valid_name;

/// What can be typed on the page. `Hash` so it can be in a `WidgetId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClipField {
    /// Only while the clip has no file: see `mark_saved`.
    Name,
    /// Frames per second.
    Speed,
}

/// The slowest a clip can be made to play here: ten seconds for one frame.
pub const MIN_FPS: f32 = 0.1;

/// The user's work: what is saved, undone and redone.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipContent {
    pub name: String,
    /// `None` only when the project had no tileset yet.
    pub tileset: Option<String>,
    pub frames: Vec<String>,
    pub fps: f32,
    pub looping: bool,
}

pub struct ClipEditor {
    /// The clip's file. `None` until it is saved for the first time.
    pub disk: Option<DiskCopy>,
    pub watch: Watched<ClipContent>,
    pub content: ClipContent,
    /// The frame that is marked: what the buttons are about, and what the preview
    /// shows while it does not play.
    pub selected: Option<usize>,
    pub playing: bool,
    /// How many seconds the preview has played.
    pub preview_t: f32,
    /// The field that gets the keyboard in the next frame.
    pub wanted: Option<ClipField>,
    /// Why the last click did nothing. It stands above the sheet until the next one.
    pub refused: Option<String>,
    /// Why it could not be saved, and what it was like then. A change may have put
    /// that right.
    error: Option<(ClipContent, String)>,
}

impl ClipEditor {
    /// A new, empty clip with pictures from `tileset`.
    pub fn new(name: &str, tileset: Option<String>) -> Self {
        let name = name.to_string();
        Self::with(ClipContent { name, tileset, frames: Vec::new(), fps: 8.0, looping: true }, None)
    }

    fn with(content: ClipContent, disk: Option<DiskCopy>) -> Self {
        ClipEditor {
            disk,
            watch: Watched::new(content.clone()),
            content,
            selected: None,
            playing: true,
            preview_t: 0.0,
            wanted: None,
            refused: None,
            error: None,
        }
    }

    /// A clip of the project in `folder`.
    pub fn open(clip: &ClipData, folder: &str) -> Self {
        let content = ClipContent {
            name: clip.name.clone(),
            tileset: Some(clip.tileset.clone()),
            frames: clip.frames.clone(),
            fps: clip.fps,
            looping: clip.looping,
        };
        Self::with(content, Some(DiskCopy::read(&SpriteAssets::clip_path(folder, &clip.name))))
    }

    /// A copy of `content` called `name`. It is work that is not saved from the
    /// start, unlike a new clip that is empty.
    pub fn copy_of(content: ClipContent, name: &str) -> Self {
        let mut copy = Self::with(ClipContent { name: name.to_string(), ..content }, None);
        copy.watch.forget_saved();
        copy.wanted = Some(ClipField::Name);
        copy
    }

    /// Puts another content in place, for undo and redo.
    pub fn set_content(&mut self, content: ClipContent) {
        self.selected = self.selected.filter(|&i| i < content.frames.len());
        self.content = content;
        self.refused = None;
    }

    /// Notes what changed since the last look.
    pub fn look(&mut self) {
        self.watch.look(&self.content, None);
    }
    pub fn is_unsaved(&self) -> bool {
        self.watch.is_unsaved(&self.content)
    }

    /// It is saved, in `disk`. From here on its name is that file's: under another
    /// one it would be a second clip, and tiles and scripts would go on playing the
    /// first. So undo does not bring back an earlier name either.
    pub fn mark_saved(&mut self, disk: DiskCopy) {
        self.disk = Some(disk);
        self.error = None;
        self.look();
        let name = self.content.name.clone();
        self.watch.rewrite(|content| content.name.clone_from(&name));
        self.watch.mark_saved(&self.content);
    }

    /// Why it could not be saved, until something about it is changed.
    pub fn error(&self) -> Option<&str> {
        self.error.as_ref().filter(|(of, _)| *of == self.content).map(|(_, why)| why.as_str())
    }
    pub fn set_error(&mut self, why: String) {
        self.error = Some((self.content.clone(), why));
    }

    /// The name of a clip that has no file yet.
    pub fn set_name(&mut self, text: &str) -> Result<(), String> {
        let name = text.trim();
        if !valid_name(name) {
            return Err("Only letters, digits, _ and - can be used in a name.".to_string());
        }
        if self.disk.is_none() {
            self.content.name = name.to_string();
        }
        Ok(())
    }

    /// Frames per second, moved inside what a clip can have. Not a number: nothing.
    pub fn set_fps(&mut self, fps: f32) {
        if fps.is_finite() {
            self.content.fps = fps.clamp(MIN_FPS, MAX_FPS);
        }
    }

    /// How many seconds it takes from the first frame to the end of the last.
    pub fn seconds(&self) -> f32 {
        self.content.frames.len() as f32 / self.content.fps
    }

    // ── The preview ───────────────────────────────────────────────────────────

    /// Whether it has played to the end, and does not begin again.
    fn is_over(&self) -> bool {
        !self.content.looping && self.preview_t >= self.seconds()
    }
    /// Whether the picture changes by itself.
    pub fn is_playing(&self) -> bool {
        self.playing && !self.content.frames.is_empty() && !self.is_over()
    }

    pub fn tick(&mut self, dt: f32) {
        if self.is_playing() {
            // From the beginning after an hour, before the steps get too coarse.
            self.preview_t = (self.preview_t + dt.max(0.0)) % 3600.0;
        }
    }

    /// The frame the preview shows: the one that plays, or else the marked one.
    pub fn preview_frame(&self) -> Option<usize> {
        let last = self.content.frames.len().checked_sub(1)?;
        if !self.playing {
            return Some(self.selected.unwrap_or(0).min(last));
        }
        let at = (self.preview_t * self.content.fps).floor() as usize;
        Some(if self.content.looping { at % (last + 1) } else { at.min(last) })
    }

    /// Stops at the frame that shows, or goes on from there. A clip that has come
    /// to its end begins again.
    pub fn toggle_play(&mut self) {
        self.refused = None;
        if self.is_playing() {
            self.selected = self.preview_frame();
            self.playing = false;
            return;
        }
        let last = self.content.frames.len().saturating_sub(1);
        let from = if self.playing { 0 } else { self.selected.unwrap_or(0) };
        let from = if from >= last && !self.content.looping { 0 } else { from };
        self.playing = true;
        // A little past its beginning, or rounding could show the one before.
        self.preview_t = (from as f32 + 0.01) / self.content.fps;
    }

    /// Goes to the next frame, or the one before, and stops there.
    pub fn step(&mut self, by: i32) {
        let count = self.content.frames.len() as i32;
        if let Some(now) = self.preview_frame() {
            self.select((now as i32 + by).rem_euclid(count) as usize);
        }
    }

    // ── The frames ────────────────────────────────────────────────────────────

    /// Marks frame `n`, and stops the preview there.
    pub fn select(&mut self, n: usize) {
        self.refused = None;
        if n < self.content.frames.len() {
            self.selected = Some(n);
            self.playing = false;
        }
    }

    /// Another frame at the end.
    pub fn add_frame(&mut self, picture: &str) {
        self.refused = None;
        self.content.frames.push(picture.to_string());
        self.selected = Some(self.content.frames.len() - 1);
    }

    /// Whether the marked frame can go one place back (-1) or on (1).
    pub fn can_move(&self, by: i32) -> bool {
        self.selected
            .and_then(|n| n.checked_add_signed(by as isize))
            .is_some_and(|to| to < self.content.frames.len())
    }
    pub fn move_selected(&mut self, by: i32) {
        self.refused = None;
        if let Some(n) = self.selected.filter(|_| self.can_move(by)) {
            let to = n.saturating_add_signed(by as isize);
            self.content.frames.swap(n, to);
            self.selected = Some(to);
        }
    }

    /// The marked frame once more, right after it.
    pub fn copy_selected(&mut self) {
        self.refused = None;
        if let Some((n, name)) =
            self.selected.and_then(|n| Some((n, self.content.frames.get(n)?.clone())))
        {
            self.content.frames.insert(n + 1, name);
            self.selected = Some(n + 1);
        }
    }

    pub fn remove_selected(&mut self) {
        self.refused = None;
        let Some(n) = self.selected.filter(|n| *n < self.content.frames.len()) else { return };
        self.content.frames.remove(n);
        self.selected = self.content.frames.len().checked_sub(1).map(|last| n.min(last));
    }

    /// Takes the pictures from another tileset. Not while there are frames: they are
    /// names of the old one's pictures.
    pub fn use_tileset(&mut self, name: &str) {
        self.refused = None;
        match &self.content.tileset {
            Some(now) if now == name => {}
            Some(_) if !self.content.frames.is_empty() => {
                self.refused = Some(
                    "All frames of a clip are from one tileset. Delete them to use another."
                        .to_string(),
                );
            }
            _ => self.content.tileset = Some(name.to_string()),
        }
    }

    /// The clip this would save, or why it cannot be.
    pub fn to_clip(&self) -> Result<ClipData, String> {
        let ClipContent { name, tileset, frames, fps, looping } = self.content.clone();
        let tileset = tileset.ok_or("it has no tileset. File > Import Tileset makes one")?;
        if frames.is_empty() {
            return Err("it has no frames yet. Click a picture to add one".to_string());
        }
        let clip = ClipData { name, tileset, frames, fps, looping };
        clip.validate()?;
        Ok(clip)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn three() -> ClipEditor {
        let mut e = ClipEditor::new("new_clip", Some("dungeon".into()));
        for r in ["a", "b", "c"] {
            e.add_frame(r);
        }
        e
    }

    #[test]
    fn the_preview_plays_at_the_clips_speed_and_stops_at_a_frame() {
        let mut e = three();
        e.set_fps(4.0);
        e.tick(0.6); // 0.6 s at 4 fps = frame 2
        assert_eq!(e.preview_frame(), Some(2));
        e.tick(0.3); // 0.9 s -> frame 3 -> wraps to 0
        assert_eq!(e.preview_frame(), Some(0));
        e.select(1);
        assert!(!e.playing, "picking a frame pauses on it");
        e.tick(10.0);
        assert_eq!(e.preview_frame(), Some(1), "paused, the clock doesn't move the preview");
        e.content.looping = false;
        e.toggle_play();
        assert_eq!(e.preview_frame(), Some(1), "it goes on from there");
        e.tick(10.0);
        assert_eq!(e.preview_frame(), Some(2), "a one-shot holds its last frame");
        assert!(!e.is_playing());
        e.toggle_play();
        assert_eq!((e.preview_frame(), e.is_playing()), (Some(0), true), "once more");
    }

    #[test]
    fn stopping_and_stepping_begin_at_the_frame_that_shows() {
        let mut e = three();
        e.set_fps(1.0);
        e.tick(1.5);
        e.toggle_play();
        assert_eq!((e.selected, e.playing), (Some(1), false));
        e.toggle_play();
        e.tick(1.0);
        e.step(1);
        assert_eq!(e.selected, Some(0), "from the third to the first");
        e.step(-1);
        assert_eq!(e.selected, Some(2));
        // At any speed it goes on from the frame it stopped at.
        for fps in [0.1, 3.0, 7.0, 24.0, 60.0] {
            e.set_fps(fps);
            for n in 0..3 {
                e.select(n);
                e.toggle_play();
                assert_eq!(e.preview_frame(), Some(n), "{fps} frames per second");
            }
        }
        let mut empty = ClipEditor::new("x", None);
        empty.step(1);
        empty.toggle_play();
        empty.remove_selected();
        empty.copy_selected();
        assert_eq!((empty.preview_frame(), empty.is_playing()), (None, false));
    }

    #[test]
    fn frames_are_moved_copied_and_taken_away() {
        let mut e = three();
        e.select(0);
        e.move_selected(1);
        assert_eq!(e.content.frames, ["b", "a", "c"]);
        assert_eq!(e.selected, Some(1));
        e.move_selected(5);
        assert_eq!(e.content.frames, ["b", "a", "c"], "out-of-range moves do nothing");
        e.copy_selected();
        assert_eq!((e.content.frames.join(""), e.selected), ("baac".to_string(), Some(2)));
        e.remove_selected();
        assert_eq!((e.content.frames.join(""), e.selected), ("bac".to_string(), Some(2)));
        e.remove_selected();
        assert_eq!((e.content.frames.join(""), e.selected), ("ba".to_string(), Some(1)));
        e.remove_selected();
        e.remove_selected();
        assert_eq!((e.content.frames.len(), e.selected), (0, None));
    }

    #[test]
    fn a_clip_with_frames_keeps_its_tileset() {
        let mut e = three();
        e.use_tileset("dungeon");
        assert!(e.refused.is_none(), "that is the one it has");
        e.use_tileset("town");
        assert_eq!(e.content.tileset.as_deref(), Some("dungeon"));
        assert!(e.refused.as_ref().unwrap().contains("one tileset"));
        e.content.frames.clear();
        e.use_tileset("town");
        assert_eq!((e.content.tileset.as_deref(), e.refused.is_none()), (Some("town"), true));
    }

    #[test]
    fn to_clip_validates_and_round_trips_through_open() {
        let mut e = three();
        e.set_name("torch").unwrap();
        e.set_fps(12.5);
        let c = e.to_clip().unwrap();
        assert_eq!((c.fps, c.frames.len()), (12.5, 3));
        let mut reopened = ClipEditor::open(&c, "no/such/project");
        assert!(!reopened.is_unsaved());
        assert_eq!(reopened.content, e.content);
        reopened.set_name("other").unwrap();
        assert_eq!(reopened.content.name, "torch", "it has a file");
        assert!(e.set_name("two words").is_err());
        e.set_fps(0.0);
        assert_eq!(e.content.fps, MIN_FPS);
        e.set_fps(f32::NAN);
        assert!(e.to_clip().is_ok());
        e.content.frames.clear();
        assert!(e.to_clip().unwrap_err().contains("no frames"));
        assert!(ClipEditor::new("x", None).to_clip().unwrap_err().contains("tileset"));
    }

    /// Undo after the first save went back to the name before it, and the next save
    /// then made a second clip.
    #[test]
    fn undo_does_not_bring_back_a_name_from_before_the_file() {
        let mut e = ClipEditor::new("new_clip", Some("dungeon".into()));
        e.add_frame("a");
        e.look();
        e.set_name("torch").unwrap();
        e.look();
        e.add_frame("b");
        e.look();
        assert_eq!(e.watch.steps(), (3, 0));
        e.mark_saved(DiskCopy::unread("torch.ron"));
        assert!(!e.is_unsaved());
        assert_eq!(e.watch.steps(), (2, 0), "the name is no step any more");
        for frames in [1, 0] {
            let before = e.watch.undo(&e.content).unwrap();
            e.set_content(before);
            e.look();
            assert_eq!((e.content.name.as_str(), e.content.frames.len()), ("torch", frames));
        }
        assert_eq!(e.watch.steps(), (0, 2));
    }

    #[test]
    fn the_reason_it_could_not_be_saved_goes_with_the_next_change() {
        let mut e = ClipEditor::new("x", Some("dungeon".into()));
        e.set_error("no frames".into());
        assert_eq!(e.error(), Some("no frames"));
        e.add_frame("a");
        assert_eq!(e.error(), None);
    }
}
