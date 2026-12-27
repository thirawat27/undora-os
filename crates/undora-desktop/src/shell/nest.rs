//! Nests: programs that were open together, kept to be opened together again. They stand at the
//! bottom of the overview, beside what was just closed.

use super::*;

/// More would not be found at a glance.
const MOST: usize = 4;
const ICONS: usize = 4;
const GAP: f32 = 12.0;

pub(super) fn kept_nests() -> Vec<Vec<String>> {
    kept("nests").map_or(Vec::new(), |text| read(&text))
}

/// The identifiers of programs, one nest on each line.
fn read(text: &str) -> Vec<Vec<String>> {
    let nests = text.lines().map(|line| line.split('\t').map(str::to_string).collect::<Vec<_>>());
    nests.filter(|nest| nest.iter().all(|id| !id.is_empty())).take(MOST).collect()
}

impl Shell {
    fn write_nests(&self) {
        let text: String = self.nests.iter().map(|nest| nest.join("\t") + "\n").collect();
        keep("nests", &text);
    }

    /// The programs that are open, once each.
    pub(super) fn open_programs(&self) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for window in &self.windows {
            let app = self.app_of(window);
            if !app.command.is_empty() && !app.id.contains(['\t', '\n']) && !found.contains(&app.id) {
                found.push(app.id);
            }
        }
        found
    }

    fn keep_nest(&mut self) {
        let nest = self.open_programs();
        if !nest.is_empty() && !self.nests.contains(&nest) {
            self.nests.insert(0, nest);
            self.nests.truncate(MOST);
            self.write_nests();
        }
    }

    /// What was closed, the nests, and the button for a new one. Says whether something was opened.
    pub(super) fn show_foot(&mut self, ui: &mut Ui, area: Rect, ground: Color) -> bool {
        let installed = |id: &String| self.apps.iter().find(|app| app.id == *id).cloned();
        let nests: Vec<Vec<App>> =
            self.nests.iter().map(|nest| nest.iter().filter_map(installed).collect()).collect();
        let open = self.open_programs();
        // One program alone is opened as fast from the bar.
        let can_keep = open.len() > 1 && !self.nests.contains(&open);
        let style = TextStyle::new(13.0).max_lines(1);
        let title = self.say(Word::KeepNest);
        let label = ui.ctx.text.layout(title, &style, None).size.x.ceil() + 56.0;

        let wide = |nest: &Vec<App>| 34.0 * nest.len().min(ICONS) as f32 + 52.0;
        let mut widths = vec![self.ashes_width(ui)];
        widths.extend(nests.iter().map(|nest| if nest.is_empty() { 0.0 } else { wide(nest) }));
        widths.push(if can_keep { label } else { 0.0 });
        let all: f32 = widths.iter().filter(|width| **width > 0.0).map(|width| width + GAP).sum();
        let row = rect(area.center().x - (all - GAP) / 2.0, area.min.y, all - GAP, area.height());
        let mut left = row.min.x;
        let mut places = widths.into_iter().map(|width| {
            let place = rect(left, row.min.y, width, row.height());
            left += if width > 0.0 { width + GAP } else { 0.0 };
            place
        });

        let mut done = false;
        if let Some(place) = places.next().filter(|place| place.width() > 0.0) {
            done |= self.show_ashes(ui, self.turn(row, place), ground);
        }
        let mut forgotten = None;
        for (index, nest) in nests.iter().enumerate() {
            let Some(place) = places.next().filter(|place| place.width() > 0.0) else { continue };
            let place = self.turn(row, place);
            ui.painter().fill(place, Corners::Capsule, ground);
            let close = self.turn(place, rect(place.max.x - 36.0, place.min.y + 10.0, 28.0, 28.0));
            let whole =
                self.turn(place, rect(place.min.x, place.min.y, place.width() - 38.0, place.height()));
            let r = spot(ui, ("nest", index), whole, false);
            for (at, app) in nest.iter().take(ICONS).enumerate() {
                let icon = rect(place.min.x + 12.0 + 34.0 * at as f32, place.min.y + 9.0, 30.0, 30.0);
                let icon = lively(ui, &r, self.turn(place, icon));
                show_icon(ui, icon, app);
            }
            let x = spot(ui, ("forget", index), close, false);
            let color = ui.surface.secondary();
            ui.painter().icon(close.center(), 14.0, icons::CLOSE, color);
            if x.clicked {
                forgotten = Some(index);
            } else if r.clicked {
                for app in nest.iter().filter(|app| !open.contains(&app.id)) {
                    self.begin(app);
                }
                done = true;
            }
        }
        if let Some(index) = forgotten {
            self.nests.remove(index);
            self.write_nests();
        }
        if let Some(place) = places.next().filter(|place| place.width() > 0.0) {
            let place = self.turn(row, place);
            ui.painter().fill(place, Corners::Capsule, ground);
            let r = spot(ui, "keep-nest", place, false);
            let (color, accent) = (ui.surface.text(), ui.ctx.theme.accent);
            let sign = self.turn(place, rect(place.min.x + 16.0, place.min.y, 18.0, place.height()));
            ui.painter().icon(sign.center(), 18.0, icons::PLUS, accent);
            let text = rect(place.min.x + 42.0, place.min.y, place.width() - 50.0, place.height());
            self.write(ui, self.turn(place, text), title, style, color);
            if r.clicked {
                self.keep_nest();
            }
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nests_are_read() {
        assert_eq!(read("foot\tthunar\n\nfirefox-esr\n"), [vec!["foot", "thunar"], vec!["firefox-esr"]]);
        assert_eq!(read("a\nb\nc\nd\ne\n").len(), MOST);
        assert!(read("").is_empty());
    }

    #[test]
    fn a_nest_has_each_open_program_once() {
        let app = |id: &str| {
            let mut app = App::unknown(id, id, None);
            app.command = vec!["true".to_string()];
            app
        };
        let window = |app: &str| Window { app: app.to_string(), ..Default::default() };
        let mut shell = Shell { apps: vec![app("foot"), app("thunar")], ..Default::default() };
        shell.windows = ["foot", "thunar", "foot", "no-such-program"].map(window).to_vec();
        assert_eq!(shell.open_programs(), ["foot", "thunar"]);
    }
}
