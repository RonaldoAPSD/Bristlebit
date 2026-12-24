// editor/impl_render/modes.rs — Full-screen mode rendering (graph editor,
// fullscreen script editor). Extracted from the single `impl_render.rs`
// (7D-3 checkpoint 5, docs/bristlebit-master-plan.md §5.4) purely to keep
// `impl_render/mod.rs` under CLAUDE.md's 750-line hard limit — no
// behavioral change from the split.

use bristlebit::renderer::color::Color;
use bristlebit::renderer::{DrawSurface, UiPainter};
use bristlebit_sim::math::Rect;

use super::super::graph_ui;
use super::super::ui::{self, STATUS_BAR, TOP_BARS};
use super::super::EditorState;

// ── Graph editor rendering ────────────────────────────────────────────────────

impl EditorState {
    pub(super) fn render_graph_mode(
        &mut self,
        renderer: &mut dyn DrawSurface,
        mouse: &bristlebit::mouse::MouseState,
        gx: i32,
        gy: i32,
    ) {
        let sw = renderer.width();
        let sh = renderer.height();

        // Resolve graph reference
        let graph =
            match self.level.grid.get(gx, gy, self.active_layer).and_then(|t| t.graph.as_ref()) {
                Some(g) => g.clone(),
                None => {
                    renderer.draw_str(0, 0, "No graph", Color::Red, Color::Black);
                    return;
                }
            };

        graph_ui::draw_graph(
            renderer,
            self.font.as_mut(),
            &self.theme,
            &graph,
            self.graph_selected_node,
            self.graph_connecting,
            mouse.cell_x,
            mouse.cell_y,
            self.graph_view_ox,
            self.graph_view_oy,
            sw,
            sh,
        );

        // Title bar (row 0)
        let tag = self
            .level
            .grid
            .get(gx, gy, self.active_layer)
            .map(|t| t.tag.clone())
            .unwrap_or_default();
        let title = format!(
            " GRAPH: {} ({},{})   Esc=back  F=layout  RClick=add  Del=remove  Same wire again=unwire",
            if tag.is_empty() { "(tile)" } else { &tag },
            gx,
            gy
        );
        let title: String = format!("{:<width$}", title, width = sw).chars().take(sw).collect();
        renderer.draw_str(0, 0, &title, Color::White, Color::DarkBlue);

        // Status bar (row 1 — help / connection hint)
        let status = if self.graph_editing_param.is_some() {
            let (prompt, buf) = self
                .graph_editing_param
                .as_ref()
                .map(|(id, b)| {
                    let kind = graph.get(*id).map(|n| &n.kind);
                    (kind.map_or("", super::super::helpers::param_prompt_for), b.as_str())
                })
                .unwrap_or_default();
            format!(" {prompt}: {buf}█")
        } else if let Some(notice) = self.graph_notice {
            format!(" {notice}")
        } else if self.graph_connecting.is_some() {
            " Drawing wire: click an input port to connect, Esc to cancel".into()
        } else {
            " LClick=select/drag  RClick=add node  Click port>wire  F=auto-layout".into()
        };
        let status: String = format!("{:<width$}", status, width = sw).chars().take(sw).collect();
        renderer.draw_str(0, 1, &status, Color::Black, Color::DarkGrey);

        // Palette overlay
        if let Some((px, py)) = self.graph_palette_open {
            graph_ui::draw_palette(
                renderer,
                &self.theme,
                self.graph_palette_scroll,
                self.graph_palette_cursor,
                px,
                py,
                sw,
                sh,
                &mut self.ui_frame,
            );
        }

        // Inline param edit overlay (show buffer in status bar — already done above)
    }
}

impl EditorState {
    /// A script, between the bars. Its inside keeps the old look until step 1-17.
    pub(super) fn render_script_mode(
        &mut self,
        renderer: &mut dyn DrawSurface,
        mouse: &bristlebit::mouse::MouseState,
    ) {
        let mut painter = UiPainter::new(renderer, self.ui_space);
        // Copied, because drawing needs `code_font` to itself.
        let script_error = self.script_error().map(|(line, msg)| (line, msg.to_string()));
        let script_selection = self.script_selection();
        let area = self.script_rect();
        self.begin_kit(mouse);
        ui::draw_script_editor(
            &mut painter,
            self.code_font.as_mut(),
            &self.theme,
            self.script.name.as_deref(),
            &self.script.buffer,
            self.script.cursor,
            self.script.scroll,
            self.script.hscroll,
            self.script.is_unsaved(),
            area,
            script_error.as_ref().map(|(line, msg)| (*line, msg.as_str())),
            script_selection,
            self.script_find_active.then_some(self.script_find_query.as_str()),
        );
        painter.clip(None);
        self.draw_top_bars(&mut painter);
        self.draw_status_bar(&mut painter, mouse);
        self.finish_kit(&mut painter);
    }

    /// Where a script is drawn: everything between the bars. In points.
    pub fn script_rect(&self) -> Rect {
        let (w, h) = self.ui_space.screen_pt();
        let unit = self.kit_unit();
        let (top, bottom) = (TOP_BARS * unit, STATUS_BAR * unit);
        Rect::new(0.0, top, w, (h - top - bottom).max(0.0))
    }
}
