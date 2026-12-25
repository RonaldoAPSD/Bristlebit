// editor/ui/panels/inspector/layers.rs — the two rows about collision layers:
// which one an object or a tile is on, and which ones an object hits.

use bristlebit::kit::{Item, Mark, Ui};
use bristlebit_sim::layers::CollisionMask;

use super::{Field, Form};

impl Form<'_> {
    /// Every layer there is to choose: those of the level, and any that is in use
    /// although the level no longer lists it.
    fn all_layers(&self, used: &[&str]) -> Vec<String> {
        let mut all = self.choices.layers.to_vec();
        for name in used {
            if !name.is_empty() && !all.iter().any(|l| l == name) {
                all.push(name.to_string());
            }
        }
        all
    }

    /// `also` are more names in use, that the list then offers too.
    pub(super) fn layer(&mut self, ui: &mut Ui, layer: &mut String, also: &[String]) {
        let used: Vec<&str> = also.iter().map(String::as_str).chain([&**layer]).collect();
        let all = self.all_layers(&used);
        ui.line("layer", |ui| {
            let now = (!layer.is_empty()).then_some(&**layer);
            let picked = self.pick_as(ui, Field::Layer, now, now.map(str::to_string), &all, 11);
            if let Some(new) = picked {
                *layer = new.unwrap_or_default();
            }
        });
    }

    pub(super) fn hits(&mut self, ui: &mut Ui, layer: &str, mask: &mut CollisionMask) {
        let used: Vec<&str> = mask.names().iter().map(String::as_str).chain([layer]).collect();
        let all = self.all_layers(&used);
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
