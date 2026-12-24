// editor/impl_render/overlays.rs — what draws over the docked panels: the
// asset drag ghost (Step 8-4) and the asset/palette modals (the palette
// editor, Step 8-2's tileset importer, Step 8-3's clip editor, the color
// picker).
//
// The modal block moved here unchanged from `impl_render/mod.rs` at Step
// 8-4 (docs/bristlebit-master-plan.md §5.7), whose own File Browser additions
// would otherwise have pushed that file past CLAUDE.md's 750-line limit.

use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Vec2;

use super::super::assets;
use super::super::pages::PageId;
use super::super::panel::PanelId;
use super::super::ui;
use super::super::EditorMode;
use super::super::EditorState;

impl EditorState {
    /// Step 8-4: while an asset is being dragged out of the File Browser,
    /// outline the palette if releasing would drop there, and draw the
    /// ghost (picture, name, what a release here would do) at the mouse.
    pub(super) fn draw_asset_drag(
        &mut self,
        painter: &mut UiPainter,
        mouse: &bristlebit::mouse::MouseState,
    ) {
        let Some(drag) = self.asset_drag.as_ref().filter(|d| d.active) else { return };
        let target = self.asset_drop_target(mouse);
        let multi_region = match &drag.asset {
            assets::AssetRef::Tileset(n) => {
                self.sprites.tilesets.get(n).is_some_and(|t| t.data.regions.len() != 1)
            }
            _ => false,
        };
        let hint = match target {
            Some(None) => "release: add to the palette".to_string(),
            Some(Some(_)) if multi_region => "release: add its regions to the palette".to_string(),
            Some(Some((x, y))) => format!("release: paint tile ({x},{y})"),
            None => "drop on the palette or a canvas tile".to_string(),
        };
        if target == Some(None) {
            let r = self.panels.get(PanelId::Palette).rect;
            ui::draw_drop_outline(painter, &self.theme, r.into());
        }
        let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        let image =
            assets::thumbnail(&drag.asset, &self.sprites, &self.file_thumbs, self.anim_time);
        ui::draw_asset_drag_ghost(
            painter,
            self.font.as_mut(),
            &self.theme,
            &drag.asset.label(),
            image,
            &hint,
            Vec2::new(px, py),
        );
    }

    /// The palette editor, the tileset importer, the clip editor and the
    /// color picker, whichever page is there: also under a question. They stand
    /// in the middle of a space that is `screen_h` high and starts at `top`.
    pub(super) fn draw_asset_modals(
        &mut self,
        painter: &mut UiPainter,
        screen_w: f32,
        top: f32,
        screen_h: f32,
    ) {
        if self.page == PageId::Tiles {
            if let Some(pal) = self.palette.tiles.get(self.palette_editing_idx) {
                ui::draw_palette_editor_modal(
                    painter,
                    self.font.as_mut(),
                    &self.theme,
                    &self.theme_chrome_tex,
                    pal,
                    &self.sprites,
                    self.anim_time,
                    self.palette_editor_focus.as_ref(),
                    screen_w,
                    top,
                    screen_h,
                    &mut self.ui_frame,
                );
            }
        }

        // Step 8-2: the tileset importer — see ui/panels/importer_panel.rs.
        if let (PageId::Tilesets, Some(imp)) = (self.page, &self.tileset_import) {
            ui::draw_tileset_import_modal(
                painter,
                self.font.as_mut(),
                &self.theme,
                &self.theme_chrome_tex,
                imp,
                screen_w,
                top,
                screen_h,
                &mut self.ui_frame,
            );
        }

        // Step 9-6: Project Settings — see ui/panels/project_settings_panel.rs.
        if let (PageId::ProjectSettings, Some(p)) = (self.page, &self.settings) {
            ui::draw_project_settings_modal(
                painter,
                self.font.as_mut(),
                &self.theme,
                &self.theme_chrome_tex,
                &p.data,
                p.watch.is_unsaved(&p.data),
                screen_w,
                top,
                screen_h,
                &mut self.ui_frame,
            );
        }

        // Step 8-3: the clip editor — see ui/panels/clip_editor_panel.rs.
        if self.page == PageId::Clips {
            let rows = self.clip_rows();
            ui::draw_clip_editor_modal(
                painter,
                self.font.as_mut(),
                &self.theme,
                &self.theme_chrome_tex,
                &self.clip,
                &rows,
                &self.sprites,
                screen_w,
                top,
                screen_h,
                &mut self.ui_frame,
            );
        }

        if let EditorMode::ColorPicker { is_fg } = &self.mode {
            let is_fg = *is_fg;
            ui::draw_color_picker_modal(
                painter,
                self.font.as_mut(),
                &self.theme,
                &self.theme_chrome_tex,
                self.color_picker_hsv,
                is_fg,
                screen_w,
                top,
                screen_h,
                &mut self.ui_frame,
            );
        }
    }
}
