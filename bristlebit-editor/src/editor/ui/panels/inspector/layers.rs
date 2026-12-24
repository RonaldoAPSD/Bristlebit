// editor/ui/panels/inspector/layers.rs — the two rows about collision layers:
// which one a tile or the player is on, and which ones it hits.

use bristlebit::kit::{Item, Mark, Ui};
use bristlebit_sim::layers::CollisionMask;

use super::{Field, Form};

impl Form<'_> {
    pub(super) fn layers(&mut self, ui: &mut Ui, layer: &mut String, mask: &mut CollisionMask) {
        let mut all = self.choices.layers.to_vec();
        for used in mask.names().iter().chain([&*layer]) {
            // One a level no longer lists is still what this object has.
            if !used.is_empty() && !all.contains(used) {
                all.push(used.clone());
            }
        }
        ui.line("layer", |ui| {
            let now = (!layer.is_empty()).then_some(&**layer);
            let picked = self.pick_as(ui, Field::Layer, now, now.map(str::to_string), &all, 11);
            if let Some(new) = picked {
                *layer = new.unwrap_or_default();
            }
        });
        ui.line("hits", |ui| {
            let on = |l: &String| mask.is_everything() || mask.names().contains(l);
            let shown = match &*mask {
                CollisionMask::Everything => "everything".into(),
                CollisionMask::Only(names) if names.is_empty() => "nothing".into(),
                CollisionMask::Only(names) => names.join(", "),
            };
            let everything = Item::new("Everything").mark(Mark::Tick(mask.is_everything()));
            let layers = all.iter().map(|l| Item::new(l.as_str()).mark(Mark::Tick(on(l))));
            let items: Vec<Item> = [everything.then_line()].into_iter().chain(layers).collect();
            let pressed = ui.several("hits", &shown, 14, &items);
            self.here(ui, Field::Mask);
            // What is ticked is what it hits. Everything ticks every layer, and
            // without it those ticks stay, as a list. The list is kept in the
            // order the level has them, and may have all of them or none.
            *mask = match pressed {
                None => return,
                Some(0) if !mask.is_everything() => CollisionMask::Everything,
                Some(0) => CollisionMask::Only(all.clone()),
                Some(n) => {
                    let ticked = |(i, l): &(usize, &String)| on(l) != (*i == n - 1);
                    let names = all.iter().enumerate().filter(ticked);
                    CollisionMask::Only(names.map(|(_, l)| l.clone()).collect())
                }
            };
        });
        if mask.hits_nothing() {
            ui.note("nothing hits this object either");
        }
    }
}
