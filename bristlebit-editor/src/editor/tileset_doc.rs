// editor/tileset_doc.rs — an open tileset: a sheet, the grid it is cut into, and
// the pictures that have a name. A document (documents/mod.rs), several of which
// can be open at once.
//
// This is the pure part: no drawing, no files, no `EditorState`. The page is
// impl_render/tileset_page.rs, and impl_state/tileset_edit.rs opens and saves.
//
// A picture is a `TilesetRegion`: a name, its first cell, and how many cells it
// covers. They are a list, and not one per cell, because a tree and its trunk may
// begin in the same cell (R213). Two pictures never share a name.

use std::path::{Path, PathBuf};

use super::documents::{DiskCopy, Watched};
use super::sprites::SpriteAssets;
use bristlebit::renderer::Texture;
use bristlebit_sim::tileset::{valid_name, TilesetData, TilesetRegion};

/// What can be typed on the page. `Hash` so it can be in a `WidgetId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TilesetField {
    /// The name of the picture that is picked, and its size in cells.
    Picture,
    Wide,
    High,
    /// The name of the tileset. Only while it has no file: see `impl_state`.
    Name,
    CellW,
    CellH,
    Margin,
    Spacing,
}

/// Some cells of the sheet, by the first one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    pub col: u32,
    pub row: u32,
    pub w: u32,
    pub h: u32,
}

impl Block {
    /// From one corner to the other, in any order.
    pub fn between(a: (u32, u32), b: (u32, u32)) -> Self {
        let (col, row) = (a.0.min(b.0), a.1.min(b.1));
        Block { col, row, w: a.0.max(b.0) - col + 1, h: a.1.max(b.1) - row + 1 }
    }
    fn of(r: &TilesetRegion) -> Self {
        Block { col: r.col, row: r.row, w: r.w, h: r.h }
    }
    fn has(&self, (col, row): (u32, u32)) -> bool {
        let inside = |v: u32, from: u32, size: u32| v >= from && v < from.saturating_add(size);
        inside(col, self.col, self.w) && inside(row, self.row, self.h)
    }
}

/// The pictures that cover a cell, by their places in the list, the smallest first:
/// a trunk before its tree. That one is meant by a click.
pub fn pictures_at(pictures: &[TilesetRegion], cell: (u32, u32)) -> Vec<usize> {
    let mut here: Vec<usize> =
        (0..pictures.len()).filter(|n| Block::of(&pictures[*n]).has(cell)).collect();
    here.sort_by_key(|n| u64::from(pictures[*n].w) * u64::from(pictures[*n].h));
    here
}

/// What is picked on the sheet: some cells, and the picture they are, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picked {
    pub block: Block,
    pub name: Option<String>,
}

/// A name that was typed for some cells. `from`: what they were called before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewName {
    /// The tileset's number in `Open`.
    pub n: u32,
    pub block: Block,
    pub from: Option<String>,
    pub to: String,
}

/// The user's work: what is saved, undone and redone.
#[derive(Debug, Clone, PartialEq)]
pub struct TilesetContent {
    pub name: String,
    pub cell: (u32, u32),
    /// Pixels between the edge of the sheet and the first cell, and between two.
    pub margin: u32,
    pub spacing: u32,
    pub pictures: Vec<TilesetRegion>,
}

pub struct TilesetDoc {
    /// The tileset's file. `None` until it is saved for the first time.
    pub disk: Option<DiskCopy>,
    pub watch: Watched<TilesetContent>,
    pub content: TilesetContent,
    /// The sheet: the project's own, or the picture that is being imported, which
    /// is copied into the project when the tileset is saved.
    pub source: PathBuf,
    pub texture: Texture,
    /// The file name of the sheet the tileset has now.
    image: Option<String>,
    /// `source` is another picture than that one.
    pub new_sheet: bool,
    pub picked: Option<Picked>,
    /// Where a drag over the sheet began.
    pub drag_from: Option<(u32, u32)>,
    /// The field that gets the keyboard in the next frame.
    pub wanted: Option<TilesetField>,
    /// Why it could not be saved.
    pub error: Option<String>,
}

impl TilesetDoc {
    /// Stands in for the one in front while none is open.
    pub fn blank() -> Self {
        Self::with(Self::fresh(String::new()), PathBuf::new(), Texture::blank(1, 1, 0))
    }

    /// A picture that is not a tileset of the project yet.
    pub fn import(source: PathBuf, texture: Texture) -> Self {
        let stem = source.file_stem().and_then(|s| s.to_str()).map(sanitize);
        Self::with(Self::fresh(stem.unwrap_or_else(|| "tileset".into())), source, texture)
    }

    /// A tileset of the project in `folder`.
    pub fn open(data: &TilesetData, folder: &str, texture: Texture) -> Self {
        let content = TilesetContent {
            name: data.name.clone(),
            cell: (data.cell_w, data.cell_h),
            margin: data.margin,
            spacing: data.spacing,
            pictures: data.regions.clone(),
        };
        let source = SpriteAssets::dir(folder).join(&data.image);
        let mut doc = Self::with(content, source, texture);
        doc.disk = Some(DiskCopy::read(&SpriteAssets::tileset_path(folder, &data.name)));
        doc.image = Some(data.image.clone());
        doc
    }

    fn fresh(name: String) -> TilesetContent {
        TilesetContent { name, cell: (16, 16), margin: 0, spacing: 0, pictures: Vec::new() }
    }
    fn with(content: TilesetContent, source: PathBuf, texture: Texture) -> Self {
        TilesetDoc {
            disk: None,
            watch: Watched::new(content.clone()),
            content,
            source,
            texture,
            image: None,
            new_sheet: false,
            picked: None,
            drag_from: None,
            wanted: None,
            error: None,
        }
    }

    /// The same pictures on another sheet: one that was drawn again, say.
    pub fn take_sheet(&mut self, source: PathBuf, texture: Texture) {
        self.new_sheet = std::fs::read(&source).ok() != std::fs::read(&self.source).ok();
        self.source = source;
        self.texture = texture;
    }

    /// Notes what changed since the last look.
    pub fn look(&mut self) {
        self.watch.look(&self.content, None);
    }
    pub fn is_unsaved(&self) -> bool {
        self.new_sheet || self.watch.is_unsaved(&self.content)
    }
    /// It is saved: as `data`, in `folder`. From here on its name is that file's, and
    /// undo does not bring back an earlier one: the next save would make a second
    /// tileset (R223).
    pub fn mark_saved(&mut self, data: &TilesetData, folder: &str) {
        self.disk = Some(DiskCopy::read(&SpriteAssets::tileset_path(folder, &data.name)));
        self.source = SpriteAssets::dir(folder).join(&data.image);
        self.image = Some(data.image.clone());
        self.new_sheet = false;
        self.error = None;
        self.look();
        self.watch.rewrite(|content| content.name.clone_from(&data.name));
        self.watch.mark_saved(&self.content);
    }

    /// Where the sheet goes when the tileset is called `name`.
    pub fn sheet_path(&self, folder: &str, name: &str) -> PathBuf {
        SpriteAssets::dir(folder).join(self.sheet_name(name))
    }
    /// R102 (§3 in the master plan): the copy keeps the SOURCE's extension — was
    /// always `<name>.png`, so a JPG/BMP/GIF sheet was copied to a `.png` name
    /// its loader then refused.
    fn sheet_name(&self, name: &str) -> String {
        if let (Some(image), false, true) = (&self.image, self.new_sheet, name == self.content.name)
        {
            return image.clone();
        }
        let ext = self.source.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
        format!("{name}.{}", ext.unwrap_or_else(|| "png".to_string()))
    }

    // ── The grid ──────────────────────────────────────────────────────────────

    /// How many cells the sheet has, across and down.
    pub fn grid(&self) -> (u32, u32) {
        let TilesetContent { cell: (w, h), margin, spacing, .. } = self.content;
        TilesetData::grid_size(self.texture.width, self.texture.height, w, h, margin, spacing)
    }
    fn fits(&self, r: &TilesetRegion) -> bool {
        let (columns, rows) = self.grid();
        r.w > 0
            && r.h > 0
            && r.col.saturating_add(r.w) <= columns
            && r.row.saturating_add(r.h) <= rows
    }

    // ── The pictures ──────────────────────────────────────────────────────────

    pub fn picture(&self, name: &str) -> Option<&TilesetRegion> {
        self.content.pictures.iter().find(|p| p.name == name)
    }
    /// The place in `pictures` of the one that is picked. After an undo the cells
    /// may be called something else than when they were picked.
    pub fn picked_at(&self) -> Option<usize> {
        let picked = self.picked.as_ref()?;
        let named = |p: &TilesetRegion| Some(&p.name) == picked.name.as_ref();
        let pictures = &self.content.pictures;
        pictures
            .iter()
            .position(named)
            .or_else(|| pictures.iter().position(|p| Block::of(p) == picked.block))
    }

    pub fn pick(&mut self, at: usize) {
        if let Some(p) = self.content.pictures.get(at) {
            self.picked = Some(Picked { block: Block::of(p), name: Some(p.name.clone()) });
        }
    }

    /// One cell was clicked. Of several pictures there, the smallest is meant, and
    /// another click goes on to the next. A cell without one can be given a name.
    pub fn click(&mut self, cell: (u32, u32)) {
        let here = pictures_at(&self.content.pictures, cell);
        let now = self.picked_at().and_then(|now| here.iter().position(|n| *n == now));
        match here.get(now.map_or(0, |now| (now + 1) % here.len())) {
            Some(&at) => self.pick(at),
            None => self.pick_cells(Block { col: cell.0, row: cell.1, w: 1, h: 1 }),
        }
    }

    /// Several cells were picked by a drag.
    pub fn pick_cells(&mut self, block: Block) {
        match self.content.pictures.iter().position(|p| Block::of(p) == block) {
            Some(at) => self.pick(at),
            None => {
                self.picked = Some(Picked { block, name: None });
                self.wanted = Some(TilesetField::Picture);
            }
        }
    }

    /// Why cells cannot be called `to`.
    pub fn why_not(&self, from: Option<&str>, to: &str) -> Option<String> {
        if !valid_name(to) {
            return Some("Only letters, digits, _ and - can be used in a name.".to_string());
        }
        let is_other = from != Some(to) && self.picture(to).is_some();
        is_other.then(|| format!("There is already a picture called {to}."))
    }

    /// Gives some cells a name, or a picture another one. It has been looked at.
    pub fn set_name(&mut self, new: &NewName) {
        let pictures = &mut self.content.pictures;
        let old = new.from.as_ref().and_then(|from| pictures.iter_mut().find(|p| p.name == *from));
        let Block { col, row, w, h } = new.block;
        match old {
            Some(p) => p.name = new.to.clone(),
            None => pictures.push(TilesetRegion { name: new.to.clone(), col, row, w, h }),
        }
        // Still what is picked, unless the user has gone on to another.
        if self.picked.as_ref().is_some_and(|p| p.block == new.block) {
            self.picked = Some(Picked { block: new.block, name: Some(new.to.clone()) });
        }
    }

    /// Takes a picture's name away. Its cells stay picked.
    pub fn remove(&mut self, name: &str) {
        self.content.pictures.retain(|p| p.name != name);
        if let Some(picked) = self.picked.as_mut().filter(|p| p.name.as_deref() == Some(name)) {
            picked.name = None;
        }
    }

    /// Makes what is picked `w` by `h` cells big, as far as the sheet goes.
    pub fn set_size(&mut self, w: u32, h: u32) {
        let (columns, rows) = self.grid();
        let at = self.picked_at();
        let Some(picked) = self.picked.as_mut() else { return };
        let block = &mut picked.block;
        block.w = w.min(columns.saturating_sub(block.col)).max(1);
        block.h = h.min(rows.saturating_sub(block.row)).max(1);
        if let Some(p) = at.and_then(|at| self.content.pictures.get_mut(at)) {
            (p.w, p.h) = (block.w, block.h);
        }
    }

    /// The tileset this would save, or why it cannot be. A picture the grid does
    /// not reach is a reason: to leave it out would delete it without a word.
    pub fn to_tileset(&self) -> Result<TilesetData, String> {
        let TilesetContent { name, cell: (cell_w, cell_h), margin, spacing, pictures } =
            &self.content;
        let (columns, rows) = self.grid();
        if columns == 0 || rows == 0 {
            return Err(format!(
                "a {}×{} image holds no whole {cell_w}×{cell_h} cell at these settings",
                self.texture.width, self.texture.height
            ));
        }
        if !valid_name(name) {
            return Err("give the tileset a name (letters, digits, '_' or '-')".to_string());
        }
        let outside: Vec<&str> =
            pictures.iter().filter(|p| !self.fits(p)).map(|p| p.name.as_str()).collect();
        if !outside.is_empty() {
            return Err(format!(
                "not on this grid any more: {}. Change the numbers, or take the names away",
                outside.join(", ")
            ));
        }
        let data = TilesetData {
            name: name.clone(),
            image: self.sheet_name(name),
            cell_w: *cell_w,
            cell_h: *cell_h,
            margin: *margin,
            spacing: *spacing,
            columns,
            rows,
            regions: pictures.clone(),
        };
        data.validate()?;
        Ok(data)
    }
}

/// A file stem made safe as a tileset name: anything outside `[A-Za-z0-9_-]`
/// becomes `_`.
pub fn sanitize(stem: &str) -> String {
    let s: String = stem
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    if s.is_empty() {
        "tileset".to_string()
    } else {
        s
    }
}

/// The stem of a picture's file, as a tileset would be called after it.
pub fn name_for(image: &Path) -> String {
    image.file_stem().and_then(|s| s.to_str()).map(sanitize).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 4×3-cell, 16 px sheet with 1 px margin and 2 px spacing:
    /// 1 + 4*16 + 3*2 + 1 = 72 wide, 1 + 3*16 + 2*2 + 1 = 54 tall.
    fn texture() -> Texture {
        Texture { id: 0, width: 72, height: 54, pixels: vec![0; 72 * 54] }
    }
    fn sheet() -> TilesetDoc {
        let mut doc = TilesetDoc::import(PathBuf::from("my sheet.png"), texture());
        (doc.content.margin, doc.content.spacing) = (1, 2);
        doc
    }
    fn name(doc: &mut TilesetDoc, block: (u32, u32, u32, u32), to: &str) {
        let (col, row, w, h) = block;
        let block = Block { col, row, w, h };
        doc.set_name(&NewName { n: 0, block, from: None, to: to.into() });
    }
    fn names(doc: &TilesetDoc) -> Vec<&str> {
        doc.content.pictures.iter().map(|p| p.name.as_str()).collect()
    }
    fn picked(doc: &TilesetDoc) -> Option<&str> {
        doc.picked_at().map(|n| doc.content.pictures[n].name.as_str())
    }

    #[test]
    fn a_new_one_is_called_after_its_file_and_cut_by_its_numbers() {
        let mut doc = sheet();
        assert_eq!(doc.content.name, "my_sheet");
        assert_eq!(doc.grid(), (4, 3));
        doc.content.cell = (0, 16);
        assert_eq!(doc.grid().0, 0);
        assert!(doc.to_tileset().is_err());
    }

    /// R213: a tree and its trunk that begin in the same cell: only one was kept.
    #[test]
    fn r213_two_pictures_that_begin_in_the_same_cell_are_both_kept() {
        let mut doc = sheet();
        name(&mut doc, (1, 0, 2, 2), "tree");
        name(&mut doc, (1, 0, 1, 1), "crown");
        let saved = doc.to_tileset().unwrap();
        let again = TilesetDoc::open(&saved, "no/such/project", texture());
        assert_eq!(names(&again), ["tree", "crown"]);
        assert_eq!(again.to_tileset().unwrap(), saved, "opening and saving changes nothing");
        // Each can be picked: the smaller one first, then the next.
        doc.click((1, 0));
        assert_eq!(picked(&doc), Some("crown"));
        doc.click((1, 0));
        assert_eq!(picked(&doc), Some("tree"));
        doc.click((1, 0));
        assert_eq!(picked(&doc), Some("crown"));
        doc.click((2, 1));
        assert_eq!(picked(&doc), Some("tree"));
        doc.click((3, 2));
        assert_eq!(picked(&doc), None, "nothing has a name there");
        assert_eq!(doc.wanted, Some(TilesetField::Picture));
    }

    #[test]
    fn a_name_belongs_to_one_picture() {
        let mut doc = sheet();
        name(&mut doc, (0, 0, 1, 1), "wall");
        name(&mut doc, (1, 0, 1, 1), "door");
        assert!(doc.why_not(Some("door"), "wall").unwrap().contains("already"));
        assert!(doc.why_not(Some("door"), "door").is_none());
        for bad in ["", "two words", "a:b", "é"] {
            assert!(doc.why_not(None, bad).is_some(), "{bad}");
        }
        doc.pick(1);
        let block = doc.picked.as_ref().unwrap().block;
        let new = NewName { n: 0, block, from: Some("door".into()), to: "gate".into() };
        doc.set_name(&new);
        assert_eq!((names(&doc), picked(&doc)), (vec!["wall", "gate"], Some("gate")));
        doc.remove("gate");
        assert_eq!((names(&doc), picked(&doc)), (vec!["wall"], None));
    }

    /// Names the grid no longer reached were left out of the file.
    #[test]
    fn a_picture_that_is_off_the_grid_stops_the_saving() {
        let mut doc = sheet();
        name(&mut doc, (0, 0, 1, 1), "wall");
        name(&mut doc, (3, 2, 1, 1), "chest");
        assert!(doc.to_tileset().is_ok());
        doc.content.cell = (30, 16);
        let why = doc.to_tileset().unwrap_err();
        assert!(why.contains("chest") && !why.contains("wall"), "{why}");
        assert_eq!(names(&doc), ["wall", "chest"], "and it is still there");
    }

    /// R211: importing a sheet again made every region one cell big.
    #[test]
    fn r211_importing_again_keeps_the_size_of_a_region() {
        let mut doc = sheet();
        name(&mut doc, (1, 1, 2, 2), "tree");
        let saved = doc.to_tileset().unwrap();
        let mut again = TilesetDoc::open(&saved, "no/such/project", texture());
        again.take_sheet(PathBuf::from("my_sheet.png"), texture());
        assert_eq!(again.to_tileset().unwrap().regions, saved.regions);
        again.pick(0);
        again.set_size(9, 1);
        let tree = &again.to_tileset().unwrap().regions[0];
        assert_eq!((tree.w, tree.h), (3, 1), "as far as the sheet goes");
    }

    #[test]
    fn a_drag_goes_in_any_direction() {
        let block = Block { col: 1, row: 0, w: 3, h: 2 };
        assert_eq!(Block::between((1, 0), (3, 1)), block);
        assert_eq!(Block::between((3, 0), (1, 1)), block);
        assert_eq!(Block::between((2, 2), (2, 2)), Block { col: 2, row: 2, w: 1, h: 1 });
    }

    #[test]
    fn r102_a_non_png_sheet_keeps_its_extension() {
        let texture = Texture { id: 0, width: 32, height: 16, pixels: vec![0; 32 * 16] };
        let doc = TilesetDoc::import(PathBuf::from("art/sheet.JPG"), texture);
        assert_eq!(doc.to_tileset().unwrap().image, "sheet.jpg");
    }

    /// A tileset file may name its sheet anything.
    #[test]
    fn a_tileset_keeps_the_sheet_it_has() {
        let mut data = sheet().to_tileset().unwrap();
        data.image = "old art.png".into();
        let doc = TilesetDoc::open(&data, "no/such/project", texture());
        assert_eq!(doc.to_tileset().unwrap().image, "old art.png");
    }
}
