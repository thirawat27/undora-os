//! The icons on the desktop: how they stand there, and what the pointer and the keys do with them.

use super::choices::{Choice, Choices};
use super::*;
use crate::desk::{self, Cell, Item, Kind};
use crate::system;
use alovira::input::Key;
use std::collections::HashSet;

/// The file with the places of the icons.
const PLACES: &str = "icons";

/// How far the pointer goes with a pressed button before that moves an icon.
const REACH: f32 = 8.0;

/// So long the desktop waits for more changes in its folder: one seldom comes alone.
const REST: Duration = Duration::from_millis(150);

/// What the icons look like now, see `Shell::icons_face`.
pub type IconsFace = (u32, Option<String>, [bool; 3], usize, u32, String);

#[derive(Default)]
pub struct Desk {
    items: Vec<Item>,
    /// The language in which they were read last.
    read: Option<usize>,
    /// The cells that were chosen, by the keys of the items, also of a disk that is not there now.
    cells: HashMap<String, Cell>,
    /// Whether they may not be written down yet.
    is_new: bool,
    /// Where each item stands on this screen.
    places: Vec<Option<Cell>>,
    /// The size of the screen without the bar, once that is known.
    room: Option<Vec2>,
    /// What the keys are for.
    selected: Option<String>,
    held: Option<Held>,
    /// Whether the wallpaper is bright below the icons.
    bright: bool,
    /// Whether the icons of Xfce need white letters there or dark ones. Without it they know it themselves.
    old_ink: Option<bool>,
    /// Whether the keyboard is here.
    pub has_keyboard: bool,
    was_used: bool,
    /// Changes whenever the icons do, or their places.
    turn: u32,
    /// The files of which small pictures were wanted already.
    wished: HashSet<(PathBuf, String)>,
}

/// An icon below a pressed button.
struct Held {
    key: String,
    from: Vec2,
    at: Vec2,
    moves: bool,
}

/// Under this name the interface that draws the icons remembers their pictures.
const PICTURES: &str = "icons";

/// The picture of a file, with the time of that file, and with its size if it could be read.
#[derive(Clone)]
struct Picture {
    path: PathBuf,
    since: Option<SystemTime>,
    image: Option<(ImageId, Vec2)>,
}

impl Shell {
    /// Whether Plumora shows them, and not Xfce or nobody.
    pub fn has_icons(&self) -> bool {
        self.login.is_none() && self.style.icons > 0 && !self.has_old_icons()
    }

    /// On another Debian the icons of Xfce belong to Xfce, and paint over our wallpaper.
    pub fn has_old_icons(&self) -> bool {
        self.whole && self.style.old_icons
    }

    /// Before Plumora had icons of its own, those of Xfce had a size that the person has chosen.
    pub(super) fn take_old_size(&self) {
        let is_known = kept("style").is_some_and(|text| text.lines().any(|line| line.starts_with("icons=")));
        if self.whole && !is_known {
            self.worker.ask("old icons", system::old_icons, |shell, way| {
                shell.style.icons = way;
                shell.style.keep();
            });
        }
    }

    /// Starts the icons of Xfce, tells them how large they are, or ends them.
    pub(super) fn tell_old_icons(&mut self) {
        if !self.whole {
            return;
        }
        if self.style.old_icons {
            system::set_old_icons(self.style.icons);
            run(&["/usr/libexec/undora-xfce-icons"]);
            look::tell_old_icons(self.desk.old_ink);
        } else {
            look::tell_old_icons(None);
            run(&["pkill", "-x", "xfdesktop"]);
        }
    }

    /// What the wallpaper is like below the icons.
    pub fn know_ground(&mut self, bright: bool, old_ink: Option<bool>) {
        (self.desk.bright, self.desk.old_ink) = (bright, old_ink);
        if self.has_old_icons() {
            look::tell_old_icons(old_ink);
        }
    }

    /// Reads what is on the desktop, if that has not been done in this language.
    pub fn follow_desk(&mut self) {
        if self.desk.read != Some(self.language.index) {
            self.read_icons();
        }
    }

    /// Nobody sees them now, or hears when they change.
    pub fn forget_icons(&mut self) {
        self.desk.read = None;
        (self.desk.has_keyboard, self.desk.held) = (false, None);
    }

    pub fn read_icons(&mut self) {
        let is_first = self.desk.read.replace(self.language.index).is_none();
        let language = self.language.clone();
        let read = move || {
            std::thread::sleep(if is_first { Duration::ZERO } else { REST });
            desk::read(&language.keys())
        };
        self.worker.ask("icons", read, Self::take_icons);
    }

    fn take_icons(&mut self, items: Vec<Item>) {
        let own = &mut self.desk;
        if own.items.is_empty() {
            own.cells = desk::read_cells(&kept(PLACES).unwrap_or_default());
        } else {
            desk::follow_name(&mut own.cells, &own.items, &items);
        }
        // A disk that comes back stands where it was. So does everything if the folder cannot be read now.
        if items.iter().any(Item::is_file) {
            own.cells.retain(|key, _| key.contains('/') || items.iter().any(|item| item.key == *key));
        }
        own.selected.take_if(|key| items.iter().all(|item| item.key != *key));
        own.items = items;
        self.place_icons();

        let wished = &mut self.desk.wished;
        let new = self.desk.items.iter().filter_map(|item| Some((item.path.clone(), item.wish.clone()?)));
        let new: Vec<_> = new.filter(|(path, wish)| wished.insert((path.clone(), wish.0.clone()))).collect();
        if !new.is_empty() {
            self.worker.ask(
                "small pictures",
                move || desk::make_small(&new),
                |shell, done| {
                    if done {
                        shell.read_icons();
                    }
                },
            );
        }
    }

    // ---- Their places

    /// The screen has so much room for them.
    pub fn give_icons_room(&mut self, width: u32, height: u32) {
        let room = Some(vec2(width as f32, height as f32));
        // The keyboard on the screen covers some of them for a while.
        if self.board.is_none() && self.desk.room != room {
            self.desk.room = room;
            self.place_icons();
        }
    }

    pub(super) fn icons_room(&self) -> Vec2 {
        self.desk.room.unwrap_or(vec2(self.screen.0 as f32, self.screen.1 as f32 - BAR_ZONE))
    }

    fn picture_size(&self) -> f32 {
        system::ICONS[self.style.icons.clamp(1, system::ICONS.len()) - 1] as f32
    }

    /// How much room an icon has with its name.
    fn cell_size(&self) -> Vec2 {
        vec2((self.picture_size() + 48.0).max(96.0), self.picture_size() + 52.0)
    }

    /// How many of them stand side by side, and one below the other.
    fn grid(&self) -> Cell {
        let (room, cell) = (self.icons_room() - Vec2::splat(2.0 * MARGIN), self.cell_size());
        ((room.x / cell.x).max(1.0) as u32, (room.y / cell.y).max(1.0) as u32)
    }

    fn cell_place(&self, (column, row): Cell) -> Rect {
        let cell = self.cell_size();
        rect(MARGIN + cell.x * column as f32, MARGIN + cell.y * row as f32, cell.x, cell.y)
    }

    fn cell_at(&self, at: Vec2) -> Cell {
        let (cell, (columns, rows)) = (self.cell_size(), self.grid());
        let index = |at: f32, size: f32, count: u32| (((at - MARGIN) / size).max(0.0) as u32).min(count - 1);
        (index(at.x, cell.x, columns), index(at.y, cell.y, rows))
    }

    pub(super) fn place_icons(&mut self) {
        if self.desk.room.is_none() {
            return;
        }
        let grid = self.grid();
        let own = &mut self.desk;
        let keys: Vec<&str> = own.items.iter().map(|item| item.key.as_str()).collect();
        own.places = desk::arrange(&keys, &own.cells, grid);
        own.turn += 1;
        // What is new stays where it came. What stands elsewhere only because this screen is too small
        // goes back on a larger one.
        for (item, place) in own.items.iter().zip(&own.places) {
            if let Some(cell) = place {
                own.cells.entry(item.key.clone()).or_insert(*cell);
            }
        }
        own.is_new = true;
    }

    /// Writes down where they stand, if that has changed.
    pub fn keep_icons(&mut self) {
        if std::mem::take(&mut self.desk.is_new) {
            let text = desk::write_cells(&self.desk.cells);
            if kept(PLACES).as_deref() != Some(&text) {
                kept::keep_whole(PLACES, &text);
            }
        }
    }

    /// So wide is the view with them: the rest of the desktop needs no memory. An icon that is moved can go
    /// everywhere.
    pub(super) fn icons_width(&self) -> u32 {
        let room = self.icons_room().x;
        if self.desk.held.as_ref().is_some_and(|held| held.moves) {
            return room as u32;
        }
        let columns = self.desk.places.iter().flatten().map(|(column, _)| column + 1).max().unwrap_or(1);
        (2.0 * MARGIN + self.cell_size().x * columns as f32).min(room) as u32
    }

    // ---- What is done with them

    /// Once neither the keyboard nor what an icon offers is here, no icon is chosen any more.
    pub fn follow_selection(&mut self) {
        let is_used = self.desk.has_keyboard || self.open == Some(View::Choices);
        if std::mem::replace(&mut self.desk.was_used, is_used) && !is_used {
            self.desk.selected = None;
        }
    }

    /// All that they look like now, beside what the pointer does.
    pub fn icons_face(&self) -> IconsFace {
        let style = &self.style;
        let look = [self.desk.bright, self.dark, self.still];
        let (turn, selected) = (self.desk.turn, self.desk.selected.clone());
        (turn, selected, look, style.icons, style.accent, style.font.clone())
    }

    pub fn leave_icon(&mut self) {
        self.desk.selected = None;
    }

    fn selected(&self) -> Option<&Item> {
        let key = self.desk.selected.as_ref()?;
        self.desk.items.iter().find(|item| item.key == *key)
    }

    pub(super) fn name_of_item(&self, item: &Item) -> String {
        let word = match item.kind {
            Kind::Home => Word::HomeFolder,
            Kind::Trash => Word::Trash,
            _ => return item.name.clone().unwrap_or_default(),
        };
        self.say(word).to_string()
    }

    /// The middle of the picture of an item, for choices that a key has opened.
    fn middle_of_item(&self, key: &str) -> Vec2 {
        let index = self.desk.items.iter().position(|item| item.key == key);
        let cell = index.and_then(|index| *self.desk.places.get(index)?);
        cell.map_or(Vec2::splat(MARGIN), |cell| self.cell_place(cell).center())
    }

    pub fn rename_icon(&mut self) {
        if let Some(item) = self.selected().filter(|item| item.is_file()).cloned() {
            self.use_item(&item, Choice::Rename);
        }
    }

    /// Shows what can be done with the one that the keys are for.
    pub fn offer_icon(&mut self) {
        if let Some(item) = self.selected().cloned() {
            let at = self.middle_of_item(&item.key);
            self.show_these(Choices::Item { item, at });
        }
    }

    fn open_item(&mut self, item: &Item, at: Vec2) {
        let path = item.path.to_string_lossy();
        match &item.kind {
            Kind::Program(app) => self.begin(app),
            Kind::Link(address) => run(&["gio", "open", address]),
            // Nobody has allowed it yet.
            Kind::Stranger => self.show_these(Choices::Item { item: item.clone(), at }),
            _ => run(&["gio", "open", &path]),
        }
    }

    pub(super) fn use_item(&mut self, item: &Item, choice: Choice) {
        let path = &item.path;
        match choice {
            Choice::OpenIt => self.open_item(item, Vec2::ZERO),
            Choice::OpenWith => desk::choose_program(path),
            Choice::Trust => {
                let path = path.clone();
                let languages = self.language.clone();
                let read = move || {
                    desk::trust(&path);
                    let text = std::fs::read_to_string(&path).unwrap_or_default();
                    apps::from_file(&path, &text, &languages.keys())
                };
                self.worker.ask("trust", read, |shell, app| {
                    shell.read_icons();
                    if let Some(app) = app {
                        shell.begin(&app);
                    }
                });
            }
            Choice::Rename => desk::rename(path),
            Choice::ToTrash => desk::move_to_trash(path),
            Choice::EmptyTrash => desk::empty_trash(),
            Choice::Eject => desk::eject(path),
            Choice::Properties => desk::show_properties(path),
            Choice::Open | Choice::Pin | Choice::Unpin | Choice::Close => {}
        }
    }

    /// An icon was let go: in the trash, in a folder, or in another cell, whose icon then takes its old one.
    fn drop_icon(&mut self, key: &str, at: Vec2) {
        let target = self.cell_at(at);
        let own = &self.desk;
        let index = |wanted: &dyn Fn(usize) -> bool| (0..own.items.len()).find(|index| wanted(*index));
        let Some(moved) = index(&|index| own.items[index].key == key) else { return };
        let there = index(&|index| own.places.get(index) == Some(&Some(target)));
        if there == Some(moved) {
            return;
        }
        if let Some(other) = there.map(|there| &own.items[there])
            && own.items[moved].is_file()
        {
            let path = &own.items[moved].path;
            match other.kind {
                Kind::Trash => return desk::move_to_trash(path),
                Kind::Home | Kind::Folder => return desk::put_into(path, &other.path, false),
                Kind::Drive => return desk::put_into(path, &other.path, true),
                _ => {}
            }
        }
        let old = own.places.get(moved).copied().flatten();
        if let (Some(there), Some(old)) = (there, old) {
            let other = self.desk.items[there].key.clone();
            self.desk.cells.insert(other, old);
        }
        self.desk.cells.insert(key.to_string(), target);
        self.place_icons();
    }

    // ---- How they are drawn

    pub(super) fn show_icons(&mut self, ui: &mut Ui) {
        self.use_icon_keys(ui);
        let id = ui.name("desktop");
        let ground = ui.interact(id, ui.ctx.screen(), Sense::Click);
        if ground.pressed || ground.secondary_clicked {
            self.desk.selected = None;
        }
        let mut pictures: Vec<Picture> = ui.ctx.get(Id::new(PICTURES));
        let mut used = Vec::new();
        for index in 0..self.desk.items.len() {
            let Some(cell) = self.desk.places.get(index).copied().flatten() else { continue };
            let (item, place) = (self.desk.items[index].clone(), self.cell_place(cell).shrink(2.0));
            let id = ui.name(&item.key);
            let r = ui.interact(id, place, Sense::Drag);
            let is_moved = self.follow_hand(ui, &item, &r);
            let is_target = self.is_target(&item, cell);
            let strength = match self.desk.selected.as_ref() == Some(&item.key) {
                _ if is_target => 1.0,
                true => 0.8,
                false if r.hovered && !is_moved => 0.35,
                false => 0.0,
            };
            let strength = ui.ctx.animate(id.with("light"), strength, Motion::SMOOTH);
            if strength > 0.0 {
                let color = if r.hovered && strength < 0.36 { Color::WHITE } else { ui.ctx.theme.accent };
                ui.painter().fill(place, 10.0, color.fade(strength * 0.5));
            }
            let picture = picture_of(ui, &mut pictures, &item);
            used.extend(picture.map(|(image, _)| image));
            ui.faded(if is_moved { 0.35 } else { 1.0 }, |ui| self.draw_icon(ui, &item, picture, place));
        }
        // The one in the hand is above all others.
        if let Some(held) = self.desk.held.as_ref().filter(|held| held.moves) {
            let item = self.desk.items.iter().find(|item| item.key == held.key).cloned();
            let place = Rect::from_center_size(held.at, self.cell_size() - Vec2::splat(4.0));
            if let Some(item) = item {
                let picture = picture_of(ui, &mut pictures, &item);
                ui.faded(0.85, |ui| self.draw_icon(ui, &item, picture, place));
            }
        }
        pictures.retain(|picture| {
            let gone = picture.image.filter(|(image, _)| !used.contains(image));
            if let Some((image, _)) = gone {
                ui.ctx.remove_image(image);
            }
            gone.is_none()
        });
        ui.ctx.set(Id::new(PICTURES), pictures);
    }

    /// Whether the icon in the hand would go into this one.
    fn is_target(&self, item: &Item, cell: Cell) -> bool {
        let takes = matches!(item.kind, Kind::Home | Kind::Trash | Kind::Drive | Kind::Folder);
        let held = self.desk.held.as_ref().filter(|held| held.moves && held.key != item.key);
        let is_file = |held: &&Held| self.desk.items.iter().any(|it| it.key == held.key && it.is_file());
        takes && held.filter(is_file).is_some_and(|held| self.cell_at(held.at) == cell)
    }

    /// What the pointer does with an icon. Whether it moves it.
    fn follow_hand(&mut self, ui: &mut Ui, item: &Item, r: &Response) -> bool {
        let at = r.pointer.unwrap_or(r.rect.center());
        if r.pressed || r.secondary_clicked {
            self.desk.selected = Some(item.key.clone());
            // Those that were drawn before this one have changed too.
            ui.ctx.request_repaint();
        }
        if r.secondary_clicked {
            self.desk.held = None;
            self.show_these(Choices::Item { item: item.clone(), at });
        } else if r.double_clicked {
            self.desk.held = None;
            self.open_item(item, at);
        } else if r.pressed {
            self.desk.held = Some(Held { key: item.key.clone(), from: at, at, moves: false });
        }
        let is_canceled = ui.ctx.input.canceled;
        let Some(held) = self.desk.held.as_mut().filter(|held| held.key == item.key) else { return false };
        if r.held {
            held.at = at;
            held.moves |= at.distance(held.from) > REACH;
            return held.moves;
        }
        let was_moved = held.moves;
        self.desk.held = None;
        if was_moved && r.released && !is_canceled {
            self.drop_icon(&item.key, at);
        }
        ui.ctx.request_repaint();
        false
    }

    /// The arrows go from one to the next, and a letter to the next one that begins with it.
    fn use_icon_keys(&mut self, ui: &mut Ui) {
        for key in ui.ctx.input.take_keys() {
            let way = match key {
                Key::Left => vec2(-1.0, 0.0),
                Key::Right => vec2(1.0, 0.0),
                Key::Up => vec2(0.0, -1.0),
                Key::Down => vec2(0.0, 1.0),
                Key::Enter => {
                    if let Some(item) = self.selected().cloned() {
                        let at = self.middle_of_item(&item.key);
                        self.open_item(&item, at);
                    }
                    continue;
                }
                Key::Delete => {
                    if let Some(item) = self.selected().filter(|item| item.is_file()).cloned() {
                        self.desk.selected = None;
                        self.use_item(&item, Choice::ToTrash);
                    }
                    continue;
                }
                _ => continue,
            };
            let now = self.desk.items.iter().position(|item| Some(&item.key) == self.desk.selected.as_ref());
            if let Some(next) = next_to(&self.desk.places, now, way) {
                self.desk.selected = Some(self.desk.items[next].key.clone());
            }
        }
        let typed = ui.ctx.input.text.trim().to_lowercase();
        if let Some(letter) = typed.chars().next() {
            let names: Vec<String> = self.desk.items.iter().map(|item| self.name_of_item(item)).collect();
            let now = self.desk.items.iter().position(|item| Some(&item.key) == self.desk.selected.as_ref());
            let first = now.map_or(0, |now| now + 1);
            let count = names.len();
            let begins = |index: &usize| {
                self.desk.places.get(*index).is_some_and(Option::is_some)
                    && names[*index].to_lowercase().starts_with(letter)
            };
            if let Some(next) = (first..first + count).map(|index| index % count).find(begins) {
                self.desk.selected = Some(self.desk.items[next].key.clone());
            }
        }
    }

    fn draw_icon(&self, ui: &mut Ui, item: &Item, picture: Option<(ImageId, Vec2)>, place: Rect) {
        let size = self.picture_size();
        let frame = rect(place.center().x - size / 2.0, place.min.y + 6.0, size, size);
        if let Some((image, shape)) = picture {
            // A small picture of a file is not always a square.
            let fitting = shape * (size / shape.x.max(shape.y).max(1.0));
            ui.painter().image(Rect::from_center_size(frame.center(), fitting), 0.0, image);
        }
        let name = self.name_of_item(item);
        let text = rect(place.min.x + 2.0, frame.max.y + 4.0, place.width() - 4.0, 16.0);
        for (index, line) in two_lines(ui, &name, text.width()).iter().enumerate() {
            let place = rect(text.min.x, text.min.y + 16.0 * index as f32, text.width(), text.height());
            self.write_name(ui, place, line);
        }
    }

    /// Letters that can be read on every wallpaper: with an edge in the other color.
    fn write_name(&self, ui: &mut Ui, place: Rect, text: &str) {
        let (ink, edge) =
            if self.desk.bright { (clock::DARK_INK, Color::WHITE) } else { (Color::WHITE, clock::DARK_INK) };
        let mut line = |by: Vec2, color: Color| {
            let place = rect(place.min.x + by.x, place.min.y + by.y, place.width(), place.height());
            write(ui, place, text, name_style(), color, 0.5);
        };
        for step in 0..8 {
            let (down, right) = (step as f32 * std::f32::consts::TAU / 8.0).sin_cos();
            line(vec2(right, down), edge.fade(0.45));
        }
        line(Vec2::ZERO, ink);
    }
}

fn name_style() -> TextStyle {
    TextStyle::new(12.5).max_lines(1)
}

/// A long name goes on in a second line, and ends there with dots.
fn two_lines(ui: &mut Ui, name: &str, width: f32) -> Vec<String> {
    let layout = ui.ctx.text.layout(name, &name_style().max_lines(0), Some(width));
    if layout.lines.len() < 2 {
        return vec![name.to_string()];
    }
    let mut letters = name.char_indices().map(|(index, _)| index);
    let second = letters.find(|index| layout.line_of(*index) > 0).unwrap_or(name.len());
    let (first, rest) = name.split_at(second);
    [first, rest].iter().map(|line| line.trim().to_string()).filter(|line| !line.is_empty()).collect()
}

/// The one that is nearest in the direction of an arrow. The first arrow finds the first one.
fn next_to(places: &[Option<Cell>], now: Option<usize>, way: Vec2) -> Option<usize> {
    let point = |(column, row): Cell| vec2(column as f32, row as f32);
    let all = places.iter().enumerate().filter_map(|(index, place)| Some((index, (*place)?)));
    let Some(from) = now.and_then(|now| *places.get(now)?).map(point) else {
        return all.min_by_key(|(_, cell)| *cell).map(|(index, _)| index);
    };
    let far = |cell: Cell| {
        let by = point(cell) - from;
        let (along, beside) = (by.x * way.x + by.y * way.y, (by.x * way.y - by.y * way.x).abs());
        (along > 0.0).then_some(along + beside * 4.0)
    };
    let near = all.filter_map(|(index, cell)| Some((index, far(cell)?)));
    near.min_by(|one, other| one.1.total_cmp(&other.1)).map(|(index, _)| index)
}

/// The picture of an item, which is read again when its file has become another one.
fn picture_of(ui: &mut Ui, pictures: &mut Vec<Picture>, item: &Item) -> Option<(ImageId, Vec2)> {
    let path = item.picture.as_ref()?;
    if let Some(known) = pictures.iter().find(|known| known.path == *path && known.since == item.since) {
        return known.image;
    }
    let image = match read_png(path) {
        Ok((width, height, pixels)) => {
            let shape = vec2(width as f32, height as f32);
            ui.ctx.add_image(width, height, pixels).map(|image| (image, shape))
        }
        Err(error) => {
            eprintln!("{}: {error}", path.display());
            None
        }
    };
    pictures.push(Picture { path: path.clone(), since: item.since, image });
    image
}

/// Takes the pictures out of the interface, which draws something else next.
pub fn forget_pictures(ctx: &mut Context) {
    let pictures: Vec<Picture> = ctx.get(Id::new(PICTURES));
    pictures.iter().filter_map(|picture| picture.image).for_each(|(image, _)| ctx.remove_image(image));
    ctx.set(Id::new(PICTURES), Vec::<Picture>::new());
}

#[cfg(test)]
mod tests {
    use super::*;
    use alovira::context::Viewport;
    use alovira::input::Event;

    fn item(key: &str, kind: Kind) -> Item {
        let name = key.trim_start_matches('/').to_string();
        Item {
            key: key.to_string(),
            name: Some(name),
            path: Path::new("/nowhere").join(key.trim_start_matches('/')),
            kind,
            picture: None,
            since: None,
            wish: None,
        }
    }

    /// Two columns of three: the home folder, the trash, and files.
    fn desktop(files: &[&str]) -> Shell {
        let mut shell = Shell { language: Language::new(0), screen: (260, 420), ..Default::default() };
        shell.desk.items = vec![item("/home", Kind::Home), item("/trash", Kind::Trash)];
        shell.desk.items.extend(files.iter().map(|name| item(name, Kind::File)));
        shell.give_icons_room(260, 420);
        assert_eq!(shell.grid(), (2, 3));
        shell
    }

    fn cell_of(shell: &Shell, key: &str) -> Option<Cell> {
        shell.desk.places[shell.desk.items.iter().position(|item| item.key == key).unwrap()]
    }

    /// Shows them once for each event.
    fn use_them(shell: &mut Shell, ctx: &mut Context, events: &[Event]) {
        let screen = vec2(260.0, 420.0);
        for (index, event) in events.iter().enumerate() {
            // Slowly, so that no two clicks are one.
            ctx.run(Viewport::new(screen, 1.0), index as f64, [event.clone()], |ctx| {
                Ui::root(ctx, |ui| shell.show_icons(ui));
            });
        }
    }

    #[test]
    fn an_icon_takes_a_free_cell_or_changes_with_another() {
        let mut shell = desktop(&["a", "b"]);
        assert_eq!((cell_of(&shell, "a"), cell_of(&shell, "b")), (Some((0, 2)), Some((1, 0))));
        let middle = |shell: &Shell, cell| shell.cell_place(cell).center();
        let at = middle(&shell, (1, 2));
        shell.drop_icon("a", at);
        assert_eq!(cell_of(&shell, "a"), Some((1, 2)));
        let at = middle(&shell, (1, 0));
        shell.drop_icon("a", at);
        assert_eq!((cell_of(&shell, "a"), cell_of(&shell, "b")), (Some((1, 0)), Some((1, 2))));
        // Far outside is the nearest cell.
        shell.drop_icon("/home", vec2(9000.0, 9000.0));
        assert_eq!((cell_of(&shell, "/home"), cell_of(&shell, "b")), (Some((1, 2)), Some((0, 0))));
        // The home folder does not go into the trash: they change their places.
        let at = middle(&shell, (0, 1));
        shell.drop_icon("/home", at);
        assert_eq!(cell_of(&shell, "/trash"), Some((1, 2)));
    }

    #[test]
    fn a_smaller_screen_forgets_no_place() {
        let mut shell = desktop(&["a"]);
        let at = shell.cell_place((1, 2)).center();
        shell.drop_icon("a", at);
        shell.give_icons_room(140, 420);
        assert_eq!(cell_of(&shell, "a"), Some((0, 2)));
        shell.give_icons_room(260, 420);
        assert_eq!(cell_of(&shell, "a"), Some((1, 2)));
        // There is no room for all of them, and also not for one.
        shell.give_icons_room(20, 20);
        assert_eq!((shell.grid(), cell_of(&shell, "a")), ((1, 1), None));
    }

    #[test]
    fn what_goes_is_forgotten_but_not_a_disk() {
        let mut shell = desktop(&["a", "b"]);
        let mut items = shell.desk.items.clone();
        items.push(item("/drive/media/me/stick", Kind::Drive));
        shell.take_icons(items.clone());
        assert_eq!(cell_of(&shell, "/drive/media/me/stick"), Some((1, 1)));
        items.retain(|item| item.is_file() && item.key != "b" || item.key == "/home");
        shell.desk.selected = Some("b".to_string());
        shell.take_icons(items);
        assert!(shell.desk.cells.contains_key("/drive/media/me/stick"));
        assert!(shell.desk.cells.contains_key("a") && !shell.desk.cells.contains_key("b"));
        assert_eq!(shell.desk.selected, None);
    }

    #[test]
    fn a_hand_moves_an_icon_only_when_it_means_to() {
        let mut shell = desktop(&["a"]);
        let mut ctx = Context::default();
        let (from, to) = (shell.cell_place((0, 2)).center(), shell.cell_place((1, 1)).center());
        let near = from + Vec2::splat(3.0);
        let down = [Event::PointerMoved(from), Event::PointerMoved(from), Event::PointerDown];
        use_them(&mut shell, &mut ctx, &down);
        assert_eq!(shell.desk.selected.as_deref(), Some("a"));
        use_them(&mut shell, &mut ctx, &[Event::PointerMoved(near)]);
        assert!(shell.desk.held.as_ref().is_some_and(|held| !held.moves));
        assert!(shell.icons_width() < 260);
        use_them(&mut shell, &mut ctx, &[Event::PointerMoved(to)]);
        // It needs the whole screen then.
        assert!(shell.desk.held.as_ref().is_some_and(|held| held.moves));
        assert_eq!(shell.icons_width(), 260);
        use_them(&mut shell, &mut ctx, &[Event::PointerUp]);
        assert_eq!(cell_of(&shell, "a"), Some((1, 1)));
        assert!(shell.desk.held.is_none());

        // A click beside them chooses none, and one with the other button offers something.
        let beside = shell.cell_place((1, 2)).center();
        use_them(&mut shell, &mut ctx, &[Event::PointerMoved(beside), Event::PointerDown, Event::PointerUp]);
        assert_eq!(shell.desk.selected, None);
        use_them(&mut shell, &mut ctx, &[Event::PointerMoved(to), Event::SecondaryClick]);
        assert_eq!(shell.open, Some(View::Choices));
        assert!(matches!(&shell.choices, Some(Choices::Item { item, .. }) if item.key == "a"));
    }

    #[test]
    fn the_keys_go_from_one_to_the_next() {
        let mut shell = desktop(&["alpha", "beta", "able"]);
        let mut ctx = Context::default();
        let mut after = |shell: &mut Shell, event: Event| {
            use_them(shell, &mut ctx, &[event]);
            shell.desk.selected.clone().unwrap_or_default()
        };
        assert_eq!(after(&mut shell, Event::Key(Key::Down)), "/home");
        assert_eq!(after(&mut shell, Event::Key(Key::Down)), "/trash");
        assert_eq!(after(&mut shell, Event::Key(Key::Right)), "able");
        assert_eq!(after(&mut shell, Event::Key(Key::Right)), "able");
        assert_eq!(after(&mut shell, Event::Key(Key::Up)), "beta");
        assert_eq!(after(&mut shell, Event::Text("a".to_string())), "able");
        assert_eq!(after(&mut shell, Event::Text("a".to_string())), "alpha");
        // The name that is shown counts.
        assert_eq!(after(&mut shell, Event::Text("H".to_string())), "/home");
        assert_eq!(after(&mut shell, Event::Text("x".to_string())), "/home");
    }

    #[test]
    fn a_choice_ends_with_the_keyboard() {
        let mut shell = desktop(&["a"]);
        shell.desk.selected = Some("a".to_string());
        shell.desk.has_keyboard = true;
        shell.follow_selection();
        shell.offer_icon();
        shell.desk.has_keyboard = false;
        shell.follow_selection();
        assert_eq!(shell.desk.selected.as_deref(), Some("a"));
        shell.open = None;
        shell.follow_selection();
        assert_eq!(shell.desk.selected, None);
    }

    #[test]
    fn a_long_name_has_two_lines() {
        let mut ctx = Context::default();
        let mut lines = Vec::new();
        for name in ["short", "a name that goes on and on", "Unbreakablelettersofalongname.tar.gz", ""] {
            ctx.run(Viewport::new(vec2(100.0, 100.0), 1.0), 0.0, [], |ctx| {
                Ui::root(ctx, |ui| lines = two_lines(ui, name, 80.0));
            });
            assert!((1..=2).contains(&lines.len()), "{lines:?}");
            // Nothing is lost but the space between them.
            assert_eq!(lines.concat().replace(' ', ""), name.replace(' ', ""));
        }
    }
}
