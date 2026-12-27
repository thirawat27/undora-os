//! The start menu: the programs, and what the search finds besides them.

use super::*;
use crate::find;
use crate::units;

/// Programs that are on the bar until the person chooses others, if they are installed.
pub(super) const PINNED: [&str; 5] =
    ["thunar", "firefox-esr", "foot", "org.xfce.mousepad", "org.gnome.Software"];

/// What the start menu shows first, after those.
const FAVORITES: [&str; 9] = [
    "atril",
    "org.xfce.ristretto",
    "io.github.celluloid_player.Celluloid",
    "galculator",
    "xarchiver",
    "xfce4-taskmanager",
    "undora-tools",
    "org.gnome.SimpleScan",
    "calamares",
];

/// What the start menu lists.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum Shelf {
    #[default]
    Favorites,
    All,
    Of(Group),
}

const SHELVES: [(Icon, Shelf); 6] = [
    (icons::STAR, Shelf::Favorites),
    (icons::APPS, Shelf::All),
    (icons::DOCUMENT, Shelf::Of(Group::Office)),
    (icons::PHOTO, Shelf::Of(Group::Media)),
    (icons::TOOLBOX, Shelf::Of(Group::Tools)),
    (icons::GEAR, Shelf::Of(Group::System)),
];

impl Shelf {
    pub(super) fn name(self) -> Word {
        match self {
            Self::Favorites => Word::Favorites,
            Self::All => Word::All,
            Self::Of(group) => group.name(),
        }
    }
}

/// What the search finds besides programs.
pub(super) enum Other {
    Sum(String),
    /// In seconds, and whether messages wait meanwhile.
    Timer(u64, bool),
    /// Of the settings.
    Page((settings::Page, &'static str, Word)),
    File(PathBuf),
    /// One that is open: its number, its title and its program.
    Window(u32, String, App),
    Deed(deeds::Deed),
    /// A program that is not installed.
    Try(String),
}

impl Shell {
    fn launch(&mut self, app: &App) {
        self.open = None;
        self.begin(app);
    }

    pub(super) fn start(&mut self, ui: &mut Ui) {
        let area = ui.area();
        let (color, line, tint) = (ui.surface.text(), ui.surface.separator(), self.tint());

        let hint = self.say(Word::Search);
        let glass = std::mem::replace(&mut ui.surface.glass, true);
        let field = ui.add(TextField::new(hint, &mut self.search).search().width(area.width()));
        ui.surface.glass = glass;
        let seen = Id::new("start-was-focused");
        if !ui.ctx.get::<bool>(seen) {
            ui.ctx.set(seen, true);
            ui.ctx.set_focus(Some(field.id));
        }
        let entered = field.submitted(ui);

        let wanted = self.search.trim().to_lowercase();
        let (found, others) = self.results(&wanted);
        // The result of a sum is what was asked for, even if a program has such a name.
        let is_sum = matches!(others.first(), Some(Other::Sum(_) | Other::Timer(..)));
        if entered
            && !is_sum
            && let Some(app) = found.first()
        {
            self.launch(&app.clone());
            return;
        } else if entered && let Some(other) = others.first() {
            self.open = None;
            return self.open_other(other);
        }

        const SIDE: f32 = 164.0;
        const FOOT: f32 = 52.0;
        let top = field.rect.max.y + 12.0;
        let bottom = area.max.y - FOOT;
        self.shelves(ui, rect(area.min.x, top, SIDE, bottom - 8.0 - top), wanted.is_empty());

        let list = Rect::from_min_max(vec2(area.min.x + SIDE + 12.0, top), vec2(area.max.x, bottom - 8.0));
        let list = self.turn(area, list);
        let (mut chosen, mut opened, mut asked) = (None, None, None);
        if found.is_empty() && others.is_empty() {
            let place = rect(list.min.x, list.min.y, list.width(), 38.0);
            let quiet = ui.surface.secondary();
            self.write(ui, place, self.say(Word::NothingFound), TextStyle::new(13.5), quiet);
        }
        ui.at(Id::new("programs"), list, |ui| {
            Scroll::vertical().height(list.height()).show(ui, |ui| {
                let rows = found.len().div_ceil(2);
                let all = ui.allocate(vec2(ui.available_width(), ROW * (rows + others.len()) as f32));
                let (first, last) = if is_sum { (1, rows + 1) } else { (0, rows) };
                for (index, other) in others.iter().enumerate() {
                    let row = if is_sum && index == 0 { 0 } else { last + index - first };
                    let place = rect(all.min.x, all.min.y + ROW * row as f32, all.width() - 4.0, ROW - 2.0);
                    let r = spot(ui, ("other", index), place, false);
                    if index == 0 && (is_sum || found.is_empty()) {
                        ui.painter().fill(place, 10.0, tint);
                    }
                    self.show_other(ui, place, other);
                    if r.clicked {
                        opened = Some(index);
                    }
                }
                let place = rect(all.min.x, all.min.y + ROW * first as f32, all.width(), ROW * rows as f32);
                let width = place.width() / 2.0;
                for (index, app) in found.iter().enumerate() {
                    let corner = place.min + vec2(width * (index % 2) as f32, ROW * (index / 2) as f32);
                    let place = self.turn(place, rect(corner.x, corner.y, width - 4.0, ROW - 2.0));
                    let r = spot(ui, ("start", &app.id), place, false);
                    // Enter starts the first one.
                    if index == 0 && !wanted.is_empty() && !is_sum {
                        ui.painter().fill(place, 10.0, tint);
                    }
                    let inner = rect(place.min.x + 8.0, place.min.y + 7.0, 32.0, 32.0);
                    show_icon(ui, self.turn(place, inner), app);
                    let text = rect(place.min.x + 50.0, place.min.y, width - 60.0, ROW - 2.0);
                    let style = TextStyle::new(13.5).max_lines(2);
                    self.write(ui, self.turn(place, text), &app.name, style, color);
                    if r.clicked {
                        chosen = Some(app.clone());
                    }
                    if r.secondary_clicked {
                        asked = Some(app.clone());
                    }
                }
            });
        });
        ui.painter().line(vec2(area.min.x, bottom), vec2(area.max.x, bottom), 1.0, line);
        self.foot(ui, rect(area.min.x, bottom + 10.0, area.width(), FOOT - 10.0));
        if asked.is_some() {
            (self.asked, self.ending) = (asked, false);
        }
        if let Some(app) = chosen {
            self.launch(&app);
        } else if let Some(other) = opened.map(|index| &others[index]) {
            self.open = None;
            self.open_other(other);
        }
    }

    /// The programs, and what else fits what is wanted. Without a wish the programs of the shelf.
    fn results(&mut self, wanted: &str) -> (Vec<App>, Vec<Other>) {
        let found: Vec<App> = if !wanted.is_empty() {
            self.apps.iter().filter(|app| app.fits(wanted)).cloned().collect()
        } else {
            match self.shelf {
                Shelf::Favorites => self.known(&PINNED).chain(self.known(&FAVORITES)).cloned().collect(),
                Shelf::All => self.apps.clone(),
                Shelf::Of(group) => self.apps.iter().filter(|app| app.group == group).cloned().collect(),
            }
        };
        let mut others: Vec<Other> = Vec::new();
        if !wanted.is_empty() {
            if let Some(length) = timer::time_in(wanted) {
                others.extend([Other::Timer(length, false), Other::Timer(length, true)]);
            }
            let comma = self.language.has_comma();
            others.extend(find::sum(wanted, comma).or_else(|| units::convert(wanted, comma)).map(Other::Sum));
            let windows = self.windows_for(wanted).into_iter();
            others.extend(windows.map(|(number, title, app)| Other::Window(number, title, app)));
            others.extend(self.deeds_for(wanted).into_iter().map(Other::Deed));
            others.extend(self.pages_for(wanted).into_iter().map(Other::Page));
            others.extend(self.files.find(wanted, 8).into_iter().map(Other::File));
            // The last hope: Debian may have it.
            if self.whole && found.is_empty() && others.is_empty() {
                others.push(Other::Try(wanted.to_string()));
            }
        }
        (found, others)
    }

    /// The groups of programs, one below the other in `column`.
    fn shelves(&mut self, ui: &mut Ui, column: Rect, is_marked: bool) {
        let (area, color, tint) = (ui.area(), ui.surface.text(), self.tint());
        // They stand closer on a low screen, such as above the keyboard on it.
        let step = (column.height() / SHELVES.len() as f32).min(40.0);
        for (index, (icon, shelf)) in SHELVES.into_iter().enumerate() {
            let top = column.min.y + step * index as f32;
            let place = self.turn(area, rect(column.min.x, top, column.width(), step - 2.0));
            let r = spot(ui, ("shelf", index), place, false);
            if is_marked && self.shelf == shelf {
                ui.painter().fill(place, 10.0, tint);
            }
            let sign = self.turn(place, rect(place.min.x + 12.0, place.min.y, 18.0, place.height()));
            ui.painter().icon(sign.center(), 18.0, icon, color);
            let text = rect(place.min.x + 40.0, place.min.y, column.width() - 48.0, place.height());
            let text = self.turn(place, text);
            self.write(ui, text, self.say(shelf.name()), TextStyle::new(13.5).max_lines(1), color);
            if r.clicked {
                self.shelf = shelf;
                self.search.clear();
            }
        }
    }

    fn open_other(&mut self, other: &Other) {
        match other {
            Other::Sum(result) => run(&["wl-copy", "--", result]),
            Other::Timer(length, focus) => self.start_timer(*length, *focus),
            Other::Page((page, ..)) => {
                self.turn_to(*page);
                self.settings.is_open = true;
                self.toggle(View::Settings);
            }
            Other::Window(number, ..) => self.wishes.push(Wish::Activate(*number)),
            Other::Deed(deed) => self.do_deed(deed),
            Other::Try(name) => run(&["undora", "try", name]),
            Other::File(path) => run(&["gio", "open", &path.to_string_lossy()]),
        }
    }

    fn show_other(&self, ui: &mut Ui, place: Rect, other: &Other) {
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let sign = self.turn(place, rect(place.min.x + 8.0, place.min.y + 7.0, 32.0, 32.0));
        let (icon, name, note) = match other {
            Other::Sum(result) => ("calculator", result.clone(), self.say(Word::Copy).to_string()),
            Other::Timer(length, focus) => {
                let (icon, word, note) = if *focus {
                    ("focus", Word::Focus, Word::DoNotDisturb)
                } else {
                    ("timer", Word::Timer, Word::OnTheBar)
                };
                (icon, format!("{} {}", self.say(word), timer::clock(*length)), self.say(note).to_string())
            }
            Other::Page((_, icon, word)) => {
                (*icon, self.say(*word).to_string(), self.say(Word::Settings).to_string())
            }
            Other::Window(_, title, app) => {
                show_icon(ui, sign, app);
                ("", title.clone(), format!("{} · {}", self.say(Word::OpenWindow), app.name))
            }
            Other::Deed(deed) => {
                ui.painter().icon(sign.center(), 20.0, deed.icon, color);
                let state = self.is_done(deed).map(|done| if done { Word::On } else { Word::Off });
                ("", self.say(deed.name).to_string(), self.say(state.unwrap_or(Word::Tools)).to_string())
            }
            Other::Try(name) => ("try", name.clone(), self.say(Word::TryOut).to_string()),
            Other::File(path) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let home = std::env::var("HOME").unwrap_or_default();
                let folder = path.parent().map(|folder| folder.display().to_string()).unwrap_or_default();
                let icon = if path.is_dir() { "folder" } else { drawing_of(&name) };
                (icon, name, folder.replacen(&home, "~", 1))
            }
        };
        if !icon.is_empty() {
            show_drawing(ui, sign, icon);
        }
        let text = |top: f32| rect(place.min.x + 50.0, place.min.y + top, place.width() - 60.0, 20.0);
        let style = TextStyle::new(13.5).max_lines(1);
        self.write(ui, self.turn(place, text(4.0)), &name, style, color);
        self.write(ui, self.turn(place, text(23.0)), &note, TextStyle::new(11.5).max_lines(1), quiet);
    }

    /// Who uses the computer, and how to end.
    fn foot(&mut self, ui: &mut Ui, area: Rect) {
        let (color, accent) = (ui.surface.text(), ui.ctx.theme.accent);
        if let Some(app) = self.asked.clone() {
            let picture = self.turn(area, rect(area.min.x + 2.0, area.min.y + 5.0, 32.0, 32.0));
            show_icon(ui, picture, &app);
            let text = rect(area.min.x + 46.0, area.min.y, area.width() - 330.0, area.height());
            let bold = TextStyle::new(14.0).weight(Weight::Bold).max_lines(1);
            self.write(ui, self.turn(area, text), &app.name, bold, color);
            let pinned = self.pins.contains(&app.id);
            let place = self.turn(area, rect(area.max.x - 280.0, area.min.y + 1.0, 234.0, 40.0));
            let r = spot(ui, "pin", place, true);
            self.line(ui, place, icons::PIN, self.say(if pinned { Word::Unpin } else { Word::Pin }), color);
            if r.clicked {
                self.pin(&app.id, !pinned);
            }
            let place = self.turn(area, rect(area.max.x - 40.0, area.min.y + 1.0, 40.0, 40.0));
            let back = spot(ui, "back", place, false);
            ui.painter().icon(place.center(), 18.0, icons::CLOSE, color);
            if r.clicked || back.clicked {
                self.asked = None;
            }
            return;
        }
        if self.ending {
            const WAYS: [(Icon, Word, &[&str]); 5] = [
                (icons::LOCK, Word::Lock, &["undora-lock"]),
                (icons::SIGN_OUT, Word::LogOut, &["undora-leave", "labwc", "--exit"]),
                (icons::MOON, Word::Sleep, &["systemctl", "suspend"]),
                (icons::REFRESH, Word::Restart, &["undora-leave", "systemctl", "reboot"]),
                (icons::POWER, Word::ShutDown, &["undora-leave", "systemctl", "poweroff"]),
            ];
            let width = area.width() / WAYS.len() as f32;
            for (index, (icon, word, command)) in WAYS.into_iter().enumerate() {
                let place = rect(area.min.x + width * index as f32, area.min.y, width - 6.0, area.height());
                let place = self.turn(area, place);
                let r = spot(ui, ("end", index), place, false);
                let sign = self.turn(place, rect(place.min.x + 10.0, place.min.y, 18.0, place.height()));
                ui.painter().icon(sign.center(), 18.0, icon, color);
                let text = rect(place.min.x + 36.0, place.min.y, width - 46.0, place.height());
                let style = TextStyle::new(13.0).max_lines(2);
                self.write(ui, self.turn(place, text), self.say(word), style, color);
                if r.clicked {
                    self.open = None;
                    run(command);
                }
            }
            return;
        }
        let name = std::env::var("USER").unwrap_or_default();
        let face = self.turn(area, rect(area.min.x + 2.0, area.min.y + 5.0, 32.0, 32.0));
        crate::login::show_face(ui, face, [&name, &name], accent);
        let text = self.turn(area, rect(area.min.x + 46.0, area.min.y, 260.0, area.height()));
        self.write(ui, text, &name, TextStyle::new(14.0).weight(Weight::Bold), color);
        for (index, icon) in [icons::POWER, icons::GEAR].into_iter().enumerate() {
            let place = rect(area.max.x - 40.0 - 44.0 * index as f32, area.min.y + 1.0, 40.0, 40.0);
            let place = self.turn(area, place);
            let r = spot(ui, ("foot", index), place, false);
            ui.painter().icon(place.center(), 19.0, icon, color);
            if r.clicked && index == 0 {
                self.ending = true;
            } else if r.clicked {
                self.toggle(View::Settings);
            }
        }
    }
}

/// Which picture a file has, by the end of its name.
fn drawing_of(name: &str) -> &'static str {
    let end = name.rsplit_once('.').map(|(_, end)| end.to_lowercase()).unwrap_or_default();
    match end.as_str() {
        "pdf" => "file-pdf",
        "doc" | "docx" | "odt" | "rtf" => "file-document",
        "xls" | "xlsx" | "ods" | "csv" => "file-sheet",
        "ppt" | "pptx" | "odp" => "file-slides",
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "bmp" | "avif" | "heic" => "file-picture",
        "mp3" | "ogg" | "opus" | "flac" | "wav" | "m4a" => "file-sound",
        "mp4" | "mkv" | "webm" | "mov" | "avi" => "file-video",
        "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "zst" | "bz2" => "file-archive",
        "deb" | "flatpakref" | "appimage" => "file-package",
        "exe" | "msi" => "file-windows",
        "ttf" | "otf" | "woff2" => "file-font",
        "html" | "htm" => "file-web",
        "rs" | "py" | "js" | "ts" | "c" | "h" | "cpp" | "sh" | "json" | "toml" | "yaml" | "yml" | "css" => {
            "file-code"
        }
        _ => "file-text",
    }
}
