// simulation/sprites.rs — the half of a script's sprite requests that needs
// a file found: `set_sprite` (a tileset region) and `play_project_clip`.
//
// Step 9-7 (docs/bristlebit-master-plan.md §5.8). The script engine queues
// these (`scripting/sprite.rs`) in the order of the calls, with every other
// change, and hands them back in `ScriptUpdateResult::writes`; this resolves
// them with the same
// `TilesetResolver` level load uses — through the simulation's own
// `LevelSource`, so this crate still never touches the filesystem itself.
// Results (and failures) are cached for the life of the level, so a script
// that calls `set_sprite` every frame reads each tileset once and warns
// about a missing region once.

use std::collections::VecDeque;
use std::rc::Rc;

use crate::components::{Animator, SpriteSource};
use crate::math::Vec2;
use crate::scripting::{LogEntry, SpriteOp, Write};
use crate::world::EntityId;

use super::tilesets::TilesetResolver;
use super::Simulation;

impl Simulation {
    /// Carries out the changes of a pass that are left, in order. The script
    /// engine does those that need no file, and stops at each one that does.
    pub(super) fn apply_writes(&mut self, mut writes: VecDeque<Write>, logs: &mut Vec<LogEntry>) {
        if writes.is_empty() {
            return;
        }
        let level_path = self.level.path.clone();
        let source = Rc::clone(&self.level_source);
        let mut resolver = TilesetResolver::new(&level_path, &*source);
        loop {
            // Returns at the end, or in front of one that takes a file.
            self.script_engine.apply_writes(&mut writes, &mut self.state, logs);
            let Some(Write::Sprite(op)) = writes.pop_front() else { break };
            match op {
                SpriteOp::Region(id, sprite) => {
                    let key = (sprite.tileset.clone(), sprite.region.clone());
                    if !self.sprite_regions.contains_key(&key) {
                        let found = resolver.resolve(&sprite);
                        if let Err(why) = &found {
                            logs.push(LogEntry::warn(format!(
                                "set_sprite({}, {}): {why}",
                                sprite.tileset, sprite.region
                            )));
                        }
                        self.sprite_regions.insert(key.clone(), found);
                    }
                    let Some(Ok((image, rect))) = self.sprite_regions.get(&key) else { continue };
                    if let Some(sp) = self.state.world.sprites.get_mut(&(id as EntityId)) {
                        sp.source = SpriteSource::Texture { path: image.clone(), src: Some(*rect) };
                        // One level cell, like a painted sprite tile, and
                        // drawn as the art is: a glyph's colour would
                        // otherwise tint the image (`set_tint` after this
                        // still can).
                        sp.size.get_or_insert(Vec2::new(1.0, 1.0));
                        sp.tint = crate::color::Color::White;
                    }
                }
                SpriteOp::ProjectClip(id, name, once) => {
                    if !self.state.clips.contains_key(&name) {
                        if self.missing_clips.contains(&name) {
                            continue;
                        }
                        match resolver.resolve_clip(&name) {
                            Ok(clip) => {
                                self.state.clips.insert(name.clone(), clip);
                            }
                            Err(why) => {
                                logs.push(LogEntry::warn(format!(
                                    "play_project_clip('{name}'): {why}"
                                )));
                                self.missing_clips.insert(name);
                                continue;
                            }
                        }
                    }
                    let eid = id as EntityId;
                    if !self.state.world.transforms.contains_key(&eid) {
                        continue;
                    }
                    // The same restart `play_clip` does (`Write::PlayClip`).
                    let animator = self
                        .state
                        .world
                        .animators
                        .entry(eid)
                        .or_insert_with(|| Animator::new(name.clone()));
                    animator.clip = name.clone();
                    animator.frame = 0;
                    animator.elapsed = 0.0;
                    animator.playing = true;
                    animator.oneshot = once;
                    if let Some(sp) = self.state.world.sprites.get_mut(&eid) {
                        sp.source = SpriteSource::Clip { name };
                        sp.size.get_or_insert(Vec2::new(1.0, 1.0));
                        sp.tint = crate::color::Color::White; // as `set_sprite`
                    }
                }
                // These need no file, so the script engine did them.
                _ => {}
            }
        }
    }
}
