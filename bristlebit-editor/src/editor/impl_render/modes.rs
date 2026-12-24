// editor/impl_render/modes.rs — the node graph, which has the whole window to
// itself and no menus, until part 7b of step 1-17.

use bristlebit::renderer::color::Color;
use bristlebit::renderer::DrawSurface;

use super::super::graph_ui;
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
