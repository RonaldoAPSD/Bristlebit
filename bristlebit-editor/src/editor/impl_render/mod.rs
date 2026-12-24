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
use super::ui::{self, TOP_BARS};
use super::EditorMode;
use super::EditorState;
use super::TextInputPurpose;

mod bars;
mod contents;
mod frames;
mod help_page;
mod inspector;
mod kit_host;
pub(super) use kit_host::zone_name;
mod map_marks;
mod map_strips;
pub(super) use map_strips::BIGGEST_BRUSH;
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

        // R69: before the screens of their own below, or a window that was resized
        // there would have its old layout back on the map.
        let (screen_w, screen_h) = self.ui_space.screen_pt();
        self.panels.apply_layout(screen_w, screen_h, self.kit_unit());

        // Script editor mode
        if matches!(self.mode, EditorMode::Script) {
            self.render_script_mode(renderer, mouse);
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
        let bars = TOP_BARS * self.kit_unit();
        let area = Rect::new(0.0, bars, screen_w, (screen_h - bars).max(0.0));
        painter.fill(area, Style::from_theme(&self.theme).back);
        let mut docked = true;
        for id in self.panels.in_draw_order() {
            if id == PanelId::Viewport {
                self.draw_map(&mut painter, grid_cursor, viewport, viewport_logical);
                self.draw_map_strips(&mut painter);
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

        self.draw_top_bars(&mut painter);
        self.draw_status_bar(&mut painter, mouse);
        if matches!(self.mode, EditorMode::OpenLevel) {
            self.draw_open_level(&mut painter);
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

        self.draw_drag_hints(&mut painter);

        if let EditorMode::Prompt(purpose) = &self.mode {
            let resize_hint = format!(
                "New size WxH (current {}x{})",
                self.level.grid.width, self.level.grid.height
            );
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

        if self.show_help {
            self.draw_help_page(&mut painter);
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
