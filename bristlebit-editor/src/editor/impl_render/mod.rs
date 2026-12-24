// editor/impl_render/mod.rs — Rendering logic for EditorState. Full-screen
// mode rendering (graph/fullscreen-script) split into `modes.rs` (7D-3
// checkpoint 5, docs/bristlebit-master-plan.md §5.4) purely to keep this file
// under CLAUDE.md's 750-line hard limit — no behavioral change from the
// split.

use bristlebit::engine::RenderContext;
use bristlebit::kit::Style;
use bristlebit::renderer::color::Color;
use bristlebit::renderer::{DrawSurface, UiPainter, UiSpace};
use bristlebit_sim::math::Rect;

use super::panel::PanelId;
use super::ui::{self, MenuState, ToolKind};
use super::EditorMode;
use super::EditorState;
use super::TextInputPurpose;

mod contents;
mod frames;
mod inspector;
mod modes;
// Step 8-4: the asset drag ghost and the asset/palette modals.
mod overlays;

// ── Main render ───────────────────────────────────────────────────────────────

impl EditorState {
    pub(super) fn handle_render(&mut self, ctx: RenderContext) {
        let RenderContext { renderer, mouse, .. } = ctx;
        self.draw(renderer, mouse);
    }

    /// The real drawing body — was `handle_render`'s own, taking the full
    /// `RenderContext` directly. Split out (7C-5, master plan §5.3) so it
    /// can run against any `DrawSurface`, not just a concrete `Renderer`:
    /// `EditorHarness` (`bristlebit-editor/tests/common/mod.rs`) calls this
    /// with a `NullRenderer` to populate `self.ui_frame` headlessly — the
    /// same `UiFrame::push` calls 7C-1 already made part of drawing itself
    /// run regardless of what actually consumes the draw calls. The real
    /// `GameState::render`/`handle_render` path above still always passes
    /// a concrete `Renderer`, auto-coerced to `&mut dyn DrawSurface` at
    /// this call site — no change to how the live app renders.
    pub fn draw(&mut self, renderer: &mut dyn DrawSurface, mouse: &bristlebit::mouse::MouseState) {
        // Phase 7 Part 1d (docs/bristlebit-phase7-plan.md): fresh every render
        // pass, unconditionally — see `ui_frame`'s own doc comment and
        // `ui/frame.rs`'s header comment for the one-frame lag this implies
        // and why it's harmless.
        self.find_hot(mouse);
        self.ui_frame.clear();
        self.sprites.begin_drawing(self.anim_time);

        // 7D-3 (docs/bristlebit-master-plan.md §5.4): captured before ANY mode
        // dispatch (including the early-return script/graph paths just
        // below) — every mode needs its own `UiSpace` snapshot ready for
        // the FOLLOWING frame's chrome hit-testing (`ui_space`'s own doc
        // comment, same one-frame-lag contract `ui_frame` already keeps),
        // not just Paint mode. Chrome doesn't actually draw through
        // `UiSpace`/`UiPainter` yet (later checkpoints of this same step)
        // — this only keeps the value itself correct and current so those
        // checkpoints have nothing left to wire up here.
        let display = renderer.display_scale();
        let ui_scale = self.effective_ui_scale(display);
        self.rebuild_fonts_if_scale_changed(ui_scale);
        self.ui_space = UiSpace::from_surface(renderer, ui_scale);
        self.fit_kit(renderer, ui_scale);

        // R69 (§3 in the master plan): `apply_layout` now runs BEFORE the
        // script/graph mode early-returns below, not after — those modes
        // used to leave `PanelManager`'s own screen size stale (a resize
        // while in fullscreen script/graph mode didn't take effect until
        // the user returned to Paint mode and back), since this call used
        // to sit after both `return`s. `metrics` (7D-3, §5.4) is a
        // `ChromeMetrics` built fresh from the CURRENT theme every frame —
        // see that type's own doc comment for why nothing here keeps a
        // stale copy across a theme switch.
        let metrics = ui::ChromeMetrics::from_theme(&self.theme);
        // 7D-3 checkpoint 7: panels are positioned in POINTS (since
        // checkpoint 3) — `apply_layout`'s own screen size must be the
        // POINTS-space screen (`self.ui_space.screen_pt()`), not
        // `renderer.pixel_width()/height()`'s raw LOGICAL size. The two
        // only ever agreed by coincidence while `ui_scale` stayed pinned
        // to `render_scale` (every earlier checkpoint of this step); once
        // a real preference can differ from the display's own scale, this
        // is the one place that difference would silently misplace every
        // panel if it read the wrong screen size.
        let (screen_pt_w, screen_pt_h) = self.ui_space.screen_pt();
        self.panels.apply_layout(screen_pt_w, screen_pt_h, &metrics, self.kit_unit());

        // Script editor mode
        if matches!(self.mode, EditorMode::Script) {
            self.render_script_mode(renderer, &metrics);
            return;
        }

        // Graph editor mode renders its own full screen.
        if let EditorMode::Graph { gx, gy } = &self.mode {
            let (gx, gy) = (*gx, *gy);
            self.render_graph_mode(renderer, mouse, gx, gy);
            return;
        }

        // `viewport` is the Viewport panel's CONTENT rect (inside its
        // border/title bar), in POINTS — what `Layout.canvas_x`/`y`/`w`/`h`
        // used to mean, now read from the one place that actually knows it
        // (7C-3, master plan §5.3, E4). Every `ui::draw_*` function below
        // and `mouse_to_grid` (`impl_state/viewport.rs`) read this SAME
        // value — see the Viewport scissor rect below for why that single
        // source of truth is what fixes R66-A. Converted to LOGICAL pixels
        // (`viewport_logical`) for the canvas draw calls specifically —
        // the canvas/viewport stays on the engine's own fixed-cell,
        // `render_scale`-only grid forever (7C-9 decision gate, §7.1),
        // never `ui_scale`.
        let viewport = self.panels.viewport().content_rect();
        let vl = self.ui_space.rect_to_logical(viewport.into());
        let viewport_logical = ui::UiRect::new(vl.x, vl.y, vl.w, vl.h);
        // 7D-3 checkpoint 7: modals (`draw_text_input`/`draw_confirm_modal`/
        // `draw_palette_editor_modal`/`draw_color_picker_modal`) center
        // themselves against the POINTS-space screen size, same reasoning
        // as `apply_layout`'s own `screen_pt_w`/`screen_pt_h` above — they
        // size themselves in points, so they must center in points.
        let (screen_w, screen_h) = (screen_pt_w, screen_pt_h);

        renderer.draw_rect_filled(
            0,
            0,
            renderer.width(),
            renderer.height(),
            ' ',
            Color::Reset,
            Color::Reset,
        );

        // 7D-3 checkpoint 7 (master plan §5.4): every chrome draw call from
        // here on goes through one `UiPainter`, built from this frame's own
        // `self.ui_space` — the choke point that actually applies
        // `ui_scale` (`painter.surface()` is the escape hatch back to the
        // raw `renderer` for the viewport/canvas calls, which stay outside
        // `UiPainter` entirely per the 7C-9 decision gate).
        let mut painter = UiPainter::new(renderer, self.ui_space);

        ui::draw_menu_toolbar(
            &mut painter,
            self.font.as_mut(),
            &self.theme,
            &metrics,
            self.active_menu,
            self.mode.toolbar_label(),
            &mut self.ui_frame,
        );

        // ── Mode resolution ──────────────────────────────────────────────────
        let grid_cursor = self.mouse_to_grid(mouse.pixel_x, mouse.pixel_y);

        let mode_label = match self.mode {
            EditorMode::Paste => Some("PASTE"),
            EditorMode::Select { cutting: true, .. } => Some("CUT"),
            EditorMode::Select { cutting: false, .. } => Some("COPY"),
            _ if self.rect_anchor.is_some() => Some("RECT"),
            _ if self.line_anchor.is_some() => Some("LINE"),
            _ => None,
        };

        self.begin_kit(mouse);
        // ── The map and the panels, back to front ────────────────────────────
        let area = Rect::new(
            0.0,
            metrics.chrome_top(),
            screen_w,
            (metrics.chrome_bottom(screen_h) - metrics.chrome_top()).max(0.0),
        );
        painter.fill(area, Style::from_theme(&self.theme).back);
        let mut docked = true;
        for id in self.panels.in_draw_order() {
            if id == PanelId::Viewport {
                self.draw_map(&mut painter, mouse, grid_cursor, viewport, viewport_logical);
                continue;
            }
            if docked && self.panels.get(id).floats {
                // Over the docked panels, and under the floating ones.
                docked = false;
                self.draw_gaps_and_strips(&mut painter);
            }
            self.draw_frame(&mut painter, id);
            if self.panels.dragged() != Some(id) {
                let inside = self.panels.get(id).content_rect();
                self.draw_contents(&mut painter, id, inside, mode_label);
            }
            if self.panels.get(id).floats {
                self.draw_floating_edge(&mut painter, id);
            }
        }
        if docked {
            self.draw_gaps_and_strips(&mut painter);
        }

        self.finish_kit(&mut painter);
        self.draw_dragged_panel(&mut painter, mode_label);

        // Step 8-4: an asset dragged out of the File Browser — drawn over
        // every panel, under modals and menus. See `overlays.rs`.
        self.draw_asset_drag(&mut painter, mouse);

        // ── Modal Overlays ───────────────────────────────────────────────────
        // The palette editor, tileset importer, clip editor and color picker
        // — moved to `overlays.rs` at Step 8-4 (this file's line limit).
        self.draw_asset_modals(&mut painter, screen_w, screen_h);

        // ── Menu dropdown (drawn over panels and canvas) ──────────────────────
        // Reset every frame, same as `ui_frame` (`clear()`, top of this
        // function) — a menu that just closed (or never opened) must not
        // leave a stale hovered row behind (R89, §3 in the master plan).
        self.menu_hover_item = None;
        if let Some(menu) = self.active_menu {
            let menu_state = MenuState {
                can_undo: self.undo.can_undo(),
                can_redo: self.undo.can_redo(),
                clipboard_full: !self.clipboard.is_empty(),
                show_palette: self.panels.is_drawn(PanelId::Palette),
                show_grid: self.show_grid,
                show_hierarchy: self.panels.is_drawn(PanelId::Hierarchy),
                show_inspector: self.panels.is_drawn(PanelId::Inspector),
                show_console: self.panels.is_drawn(PanelId::Console),
                show_file_browser: self.panels.is_drawn(PanelId::FileBrowser),
                show_physics: self.show_physics,
                active_tool: match &self.mode {
                    EditorMode::Paint(t) => *t,
                    _ => ToolKind::Paint,
                },
                inspecting: matches!(self.mode, EditorMode::Inspect),
                copying: matches!(self.mode, EditorMode::Select { cutting: false, .. }),
                cutting: matches!(self.mode, EditorMode::Select { cutting: true, .. }),
                pasting: matches!(self.mode, EditorMode::Paste),
                active_layer: self.active_layer,
                current_theme: self.theme.name.clone(),
                current_ui_scale: self.prefs.ui_scale,
            };

            // R89 (§3 in the master plan): was raw `mouse.pixel_x/y`
            // (LOGICAL pixels) compared against `draw_menu_dropdown`'s own
            // POINTS-space row rects — the same unit mismatch as R88,
            // this dropdown's own sibling code path that fix never
            // touched. `logical_to_pt` here matches
            // `handle_menu_dropdown_click`'s own conversion exactly
            // (`input/panels/menu_bar.rs`), so the hover highlight can
            // never disagree with where a click on the same frame would
            // actually land again.
            let (mouse_x_pt, mouse_y_pt) =
                self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
            self.menu_hover_item = ui::draw_menu_dropdown(
                &mut painter,
                self.font.as_mut(),
                &self.theme,
                &metrics,
                menu,
                &self.available_themes,
                mouse_x_pt,
                mouse_y_pt,
                &menu_state,
                &mut self.ui_frame,
            );
        }

        // ── Title bar ─────────────────────────────────────────────────────────
        let full_name = match &self.project_name {
            Some(pn) => format!("{} / {}", pn, self.grid.name),
            None => self.grid.name.clone(),
        };
        let title_name = self.save_message.as_deref().unwrap_or(&full_name);
        ui::draw_title_bar(
            &mut painter,
            self.font.as_mut(),
            &self.theme,
            &metrics,
            title_name,
            self.unsaved,
            self.undo.len(),
            self.undo.redo_len(),
            self.scroll,
            (self.grid.width, self.grid.height),
        );

        // ── Status / text input ───────────────────────────────────────────────
        let tile_under = grid_cursor.and_then(|(gx, gy)| self.grid.get(gx, gy, self.active_layer));

        let mode_hint = if matches!(self.mode, EditorMode::Inspect) {
            "SELECT mode: click canvas to inspect tile  Q=exit select".to_string()
        } else if matches!(self.mode, EditorMode::Paste) {
            "PASTE H=flipX J=flipY []=rotate  click=stamp  Esc=cancel".to_string()
        } else if matches!(self.mode, EditorMode::Select { cutting: true, .. }) {
            "CUT: drag to select, Esc=cancel".to_string()
        } else if matches!(self.mode, EditorMode::Select { cutting: false, .. }) {
            "COPY: drag to select, Esc=cancel".to_string()
        } else if self.rect_anchor.is_some() {
            format!("RECT: {} — release to fill", self.palette.current().name)
        } else if let Some(anchor) = self.line_anchor {
            format!("LINE from ({},{}) — press L to stamp", anchor.0, anchor.1)
        } else {
            String::new()
        };

        ui::draw_status_bar(
            &mut painter,
            self.font.as_mut(),
            &self.theme,
            &metrics,
            mouse,
            &self.palette,
            self.show_grid,
            &self.save_path,
            tile_under,
            &mode_hint,
            self.scroll,
            self.active_layer,
            self.erase_size,
            // R88 (§3 in the master plan): `vl`/`viewport_logical` — the
            // LOGICAL-pixel conversion of `viewport` via
            // `self.ui_space.rect_to_logical` (computed just above,
            // "Converted to LOGICAL pixels" comment) — not the raw
            // POINTS-space `viewport.x/y` this used to pass. `mouse.pixel_x
            // /y` (what `draw_status_bar` subtracts this from, chrome.rs)
            // is logical, per the 7C-9 decision gate the comment there
            // cites; passing points mixed two different units whenever
            // `ui_scale != render_scale`, silently scaling the readout by
            // their ratio — invisible at the common `ui_scale ==
            // render_scale` case (points and logical coincide there), which
            // is why this survived undetected. `mouse_to_grid`
            // (`impl_state/viewport.rs`) already did this conversion
            // correctly; this call site just wasn't matching it, despite
            // its own old comment claiming it did.
            (vl.x, vl.y),
            self.zoom,
        );

        let bar = Rect::new(0.0, metrics.chrome_bottom(screen_h), screen_w, metrics.bar_h);
        self.draw_drag_hints(&mut painter, bar);

        if let EditorMode::Prompt(purpose) = &self.mode {
            let resize_hint =
                format!("New size WxH (current {}x{})", self.grid.width, self.grid.height);
            let prompt = match purpose {
                TextInputPurpose::LevelName => "Level name",
                TextInputPurpose::SaveAs => "Save as",
                TextInputPurpose::ScriptPath { .. } => "Script path",
                TextInputPurpose::TileNextLevel { .. } => "Exit level path",
                TextInputPurpose::TileTag { .. } => "Tile tag",
                TextInputPurpose::TileGlyph { .. } => "Glyph char",
                TextInputPurpose::NamedSpawn => "Spawn name",
                TextInputPurpose::ResizeLevel => resize_hint.as_str(),
                TextInputPurpose::CollisionLayers => {
                    "Collision layers (separated by commas or spaces; up to 32)"
                }
                TextInputPurpose::NewLevelName => "New level name",
                TextInputPurpose::PaletteName => "Palette item name",
                TextInputPurpose::NewScriptName => "New script name (e.g. scripts/ai.rhai)",
                TextInputPurpose::NewSceneName => "Scene name (e.g. pause, inventory)",
                TextInputPurpose::PaletteFgCustom => "Custom FG Hex (e.g. #FF8C00)",
                TextInputPurpose::PaletteBgCustom => "Custom BG Hex (e.g. #222222)",
                TextInputPurpose::ProjectSetting(field) => field.prompt(),
            };
            ui::draw_text_input(
                &mut painter,
                self.font.as_mut(),
                &self.theme,
                &self.theme_chrome_tex,
                prompt,
                &self.prompt_buffer,
                screen_w,
                screen_h,
            );
        }

        // Help screen overlay.
        if self.show_help {
            let vp = self.panels.viewport();
            ui::draw_help_overlay(
                &mut painter,
                self.font.as_mut(),
                &self.theme,
                vp.content_rect().into(),
            );
        }

        if let EditorMode::Modal(m) = &self.mode {
            ui::draw_confirm_modal(
                &mut painter,
                self.font.as_mut(),
                &self.theme,
                &self.theme_chrome_tex,
                &m.title,
                &m.message,
                screen_w,
                screen_h,
                &mut self.ui_frame,
            );
        }

        if let EditorMode::Question(q) = &self.mode {
            ui::draw_question(
                &mut painter,
                self.font.as_mut(),
                &self.theme,
                &self.theme_chrome_tex,
                q,
                screen_w,
                screen_h,
                &mut self.ui_frame,
            );
        }

        if let EditorMode::ContextMenu(cm) = &self.mode {
            ui::draw_context_menu(
                &mut painter,
                self.font.as_mut(),
                &self.theme,
                &self.theme_chrome_tex,
                cm,
                &mut self.ui_frame,
            );
        }
    }
}
