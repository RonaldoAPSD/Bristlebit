# Bristlebit — Editor Theming Reference

**Written against:** `claude` branch, v0.5.7-b, `bristlebit/src/theme.rs` (7D-1), `bristlebit-editor/src/editor/theme_loader.rs` (7D-2/7D-4), `bristlebit/examples/gen_bristle_clean_theme.rs`, `bristlebit/src/renderer/{ui_space,ui_painter}.rs` (7D-3, all 7 checkpoints landed).
**Status:** built and in use. Since step 1-17 everything in the editor is made of the UI kit (`bristlebit/src/kit/`), or drawn in its units. The kit takes its COLOURS and fonts from the theme, and its sizes from `kit/style.rs`. The start screen followed in step 1-18. The size of the interface is a preference of the user and not of a theme (§6).

---

## 1. What a theme controls

A theme is the editor's OWN chrome: panels, menus, modals, the inspector, text fields. It never touches:

- **The map** — it stays on the engine's own renderer, whatever the theme (the 7C-9 decision gate, master plan §7.1).
- **Semantic content colors** — console log levels (error/warning/info), hierarchy entity-kind colors (player/spawn), file-browser icon-kind colors (dir/level/script), Rhai syntax highlighting, the colours of the groups of nodes and of the wires in a graph, and the raw HSV/RGB swatches in the color picker. These signal MEANING, not decorative chrome, and stay hardcoded at their own call sites regardless of theme — each one has an inline comment saying so.

Everything else draws through the active `Theme`, by `Style::from_theme`.

## 2. File format

A theme lives at `themes/<name>/`, beside the program or in the repository, with two files:

- `theme.ron` — a serialized `ThemeData` (`bristlebit/src/theme.rs`):
  ```rust
  pub struct ThemeData {
      pub name: String,
      pub palette: BTreeMap<PaletteRole, Color>,
      pub chrome_path: String,       // relative to the theme's own directory
      pub slices: BTreeMap<SliceRole, NineSlice>,
      pub font: FontChoice,
      pub code_font: Option<FontChoice>,  // 7D-3 — None falls back to `font`
      pub font_sizes: FontSizes,
      pub metrics: Metrics,
  }
  ```
  `ui_scale` (a `u8`) used to live here — removed at 7D-3 (docs/bristlebit-master-plan.md §5.4): it's a user/display preference, not a property of a theme, and now lives in `EditorPrefs` (`bristlebit-editor/src/editor/prefs.rs`) instead. `#[serde(default)]` on `code_font` and serde's own default "ignore unknown fields" behavior mean a `theme.ron` written before this step — no `code_font` key, a stray `ui_scale: N,` line — still loads unchanged.
- The chrome atlas PNG named by `chrome_path` (by convention, `chrome.png`, sitting next to `theme.ron`).

`Theme::load(&mut AssetManager, dir)` reads `<dir>/theme.ron`, resolves `chrome_path` through the given `AssetManager`, and never fails outward — a missing or unparsable `theme.ron`, or a chrome image the `AssetManager` itself can't find, both degrade to `Theme::fallback()` (loud magenta chrome, an empty palette, the built-in bitmap font) rather than stopping the editor from opening. A role missing from an otherwise-valid theme's palette is a separate, per-lookup fallback: `Theme::role_color` returns loud magenta for that one role; `Theme::slice` returns `None` (the caller draws a flat fallback fill, never fabricated 9-slice geometry).

## 3. Palette roles

`PaletteRole` (`bristlebit/src/theme.rs`) is what a color is FOR, not a specific value — a theme restyles the whole editor by remapping roles, not by every draw call site naming a raw RGB literal.

| Role | Used for |
|---|---|
| `PanelBg` | Panel/dock/menu background fills |
| `PanelBorder` | Behind the panels, borders, quiet buttons, the line around a node |
| `TitleBg` / `TitleText` | Title-bar strips (the main title bar, panel titles, modal titles) |
| `TextPrimary` | Ordinary body text |
| `TextDim` | Secondary/hint text, separators, disabled items |
| `Accent` | Highlighted/active state — the active dock tab, a hovered menu item, a focused field, the mode indicator |
| `Good` | Good news: a message that something worked, a full bar (step 1-11). A theme without it shows magenta there |
| `Danger` | Destructive actions and error states (a Delete button, the script editor's error line) |
| `InputBg` / `InputText` | Editable-field surfaces — text-input modals, the inspector's value rows, the script editor's buffer |
| `Selection` | Selected text/row highlight |
| `TabActive` / `TabInactive` | Reserved for a future themed tab-strip role beyond the flat `Accent`/`TextDim` pairing the panel tabs use today |

Text on an `Accent` background has the colour of `InputBg` (`Style::on_accent`).

## 4. Slice roles and authoring a chrome atlas

*Since step 1-17 nothing draws these: the UI kit uses the colours alone, and the code that drew them is gone. A theme file may still have them, and loads as before.*

`SliceRole` names which 9-slice region of the chrome atlas draws a given widget kind: `Panel`, `TitleBar`, `Button`, `ButtonHover`, `ButtonPressed`, `ButtonDisabled`, `Input`, `TabActive`, `TabInactive`, `Scrollbar`, `Checkbox`, `ResizeGrip`.

Each `NineSlice { src: Rect, border: (f32, f32, f32, f32) }` names a source rectangle in the atlas texture and how many of its edge pixels are the fixed, unstretched border (left, top, right, bottom) — the rest of the rect stretches to fill whatever destination size a draw call asks for.

**How `bristle-clean` was built** (`bristlebit/examples/gen_bristle_clean_theme.rs`): a theme's chrome atlas doesn't need to be hand-drawn pixel art. `bristle-clean`'s 12-region atlas is generated from a small Rust program — a `COLS`-wide grid of `CELL`×`CELL` cells (128×96px, 4 columns × 3 rows, 32px cells), each with a `BORDER`-px (6px) solid-color border and a solid-color fill, computed from the same constants that write `theme.ron`'s `Rect`/`border` values — so the PNG and the RON file can't drift apart the way hand-transcribing pixel coordinates into a text file risks. Run `cargo run --example gen_bristle_clean_theme` to regenerate it after editing the palette or geometry in that file; the output is committed to git like any other generated content in this repo.

A hand-painted pixel-art atlas is equally valid — `Theme::load` only cares that `chrome_path` resolves to a real image and that `theme.ron`'s `slices` name real sub-rects within it. The generator approach is what this repo happens to use for its own flat, modern-dev-console-styled theme; a more ornate theme (rounded corners, gradients, per-role border asymmetry) is just a different `NineSlice` per role in a hand-authored PNG.

## 5. Font

`FontChoice` is either `Bitmap` (the engine's built-in `font8x8` glyph atlas, no file to load) or `Ttf { path }` (a TTF file `TtfFont` rasterizes). `path` is NOT joined with the theme's own directory the way `chrome_path` is — a theme's font isn't "inside" the theme directory the way its own atlas is, so the path is repo-root-relative like any other on-disk path this codebase stores (level `script`/`next_level` fields, demo audio paths). `bristle-clean` uses `bristlebit/assets/fonts/CascadiaMono.ttf`.

`code_font: Option<FontChoice>` (7D-3, docs/bristlebit-master-plan.md §5.4) is the script editor's own monospace font — `None` (every theme before this step, `bristle-clean` included) falls back to `font` itself. Kept separate because a theme's body text can be proportional while the script editor's own column math needs a genuinely monospace face; `bristle-clean` leaves it `None` since its body font, Cascadia MONO, already is one.

`font_sizes: FontSizes { small, body, heading }` names three sizes. The UI kit has its own (`FONT` and `FONT_SMALL` in `kit/style.rs`), so these only matter to the few places outside it, such as the picture that follows the mouse while a file is dragged.

## 6. Metrics and UI scale

`Metrics { padding, border, row_h, min_target }` is read and written with a theme. Since step 1-17 the sizes of the editor come from the UI kit (`kit/style.rs`, measured in the agreed pictures) and not from here.

**UI scale is not a theme property.** `ui_scale` used to be a `ThemeData` field (removed at 7D-3's first checkpoint, §2 above) — a display/user preference doesn't belong to a shipped theme file, since two people using the same theme on different monitors want different scales. It's `UiScaleChoice` (`Auto`, a fixed whole step `1..=4`, or the dedicated `OnePointFive` — 7D-4 follow-up, docs/bristlebit-master-plan.md §5.4) in `EditorPrefs` (`bristlebit-editor/src/editor/prefs.rs`), persisted per-user at `%APPDATA%\Bristlebit\editor_prefs.ron` on Windows (`$XDG_CONFIG_HOME/bristlebit/` else `$HOME/.config/bristlebit/` elsewhere) alongside the active theme name and the panel layout, resolved against the display's real DPI reading for `Auto` (`round(os_scale_factor * 2)`, clamped `1..=8` — 100% OS scale resolves to `2`, matching the size the editor always drew at before this preference existed). `UiSpace::ui_scale`/`UiScaleChoice::resolve` are `f32`, not `u32` — `1.5` needed a real (if still fully discrete — the menu offers no free-entry value) fractional scale to flow through.

**Changing it live.** Edit > Editor Settings, under Look, offers `Auto`/`2x`/`3x`/`4x` beside **size**, with a mark on whichever is active (`1x` and `1.5x` did nothing and are gone since step 1-20; a size without room in the window is grey, and a line says what it needs), and the themes beside **theme**. Picking one persists immediately and takes effect on the very next frame — no restart, and the choice survives one (`editor_prefs.ron` is read back on the next launch). 1 point = the chosen scale's own count of PHYSICAL pixels, independent of the display's own DPI-derived render scale (`R`, floored at `MIN_UI_SCALE = 2` — see R48/R21 in §3.2) — the two only coincide by construction at `Auto`'s own default resolution; picking a fixed value that diverges from `R` (say `2x` on a 200%-scaled display, where `R` is already `4`) is exactly the case this step's own `UiSpace` (`bristlebit::renderer::ui_space.rs`) exists to make correct, not just the common `S == R` one.

A UI scale much larger than the window can comfortably fit will overlap chrome TEXT (two independently-positioned labels on the same bar can collide once each is drawn at a much bigger physical size) — an expected consequence of choosing an extreme scale on a small window, the same way real OS-level display scaling can truncate text in an app that wasn't designed for it, not a hit-testing defect: every panel, button, and menu item stays exactly where it's drawn and exactly as clickable, however cramped the text inside it looks.

## 7. What still ignores UI scale

The map and play mode stay on the engine's own cells of 8 by 16 pixels, or the project's world cell, on purpose: they are the game's own picture. Everything else, the start screen included, has the size the user chose.

## 8. Switching themes at runtime

Edit > Editor Settings, beside **theme**, lists every subdirectory of `themes/` with a real `theme.ron` in it, scanned once at editor startup (`theme_loader::list_available_themes`) — a theme dropped into `themes/` while the editor is already running needs a restart to appear. Picking an entry calls `EditorState::switch_theme`, which loads the theme's colours and fonts again in place, no restart needed.

A missing/unreadable `themes/` directory (or one with no valid theme subdirectory) still leaves one selectable entry — `bristle-clean` — rather than leaving the list empty, the same "always something to fall back to" contract `Theme::load` itself keeps at the single-theme level.

## 9. Shipped themes

- **`bristle-clean`** — the one theme shipping today. Flat, modern-dev-console styling: dark neutral panels (`#1b1e24` background), an amber accent (`#e8a33d`), Cascadia Code for all chrome text, the engine's own bitmap-font viewport left untouched (the "hybrid" style, picked over an all-bitmap alternative after comparing both live in an interactive mockup).
- **`bristle-pixel`** — named in the original plan (all-bitmap, no TTF) but not built. Deferred, not abandoned: a genuine pixel-art style is a design decision a human should make, not something a coding agent should guess at and ship as placeholder art passed off as a real second theme.
