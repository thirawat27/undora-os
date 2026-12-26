//! The pages on which one of many things is chosen, and the one that puts a date together.

use super::*;
use crate::dates::{Built, SIGNS};

/// One of many: what people read, what else there is to know, and what it looks like.
pub struct Choice {
    name: String,
    detail: String,
    look: Look,
    on: bool,
}

enum Look {
    None,
    Program(Option<PathBuf>),
    Drawing(&'static str),
    /// Two or three letters, for what has no picture.
    Letters(String),
}

const LINE: f32 = 48.0;
/// With more than this a list can be searched, and what is chosen comes first.
const MANY: usize = 9;
const PREVIEW: f32 = 196.0;
/// How high the bar is on the desktop.
const BAR: f32 = 56.0;
const FORM: f32 = 46.0;

impl Choice {
    fn new(name: String, on: bool) -> Self {
        Self { name, detail: String::new(), look: Look::None, on }
    }

    fn with(self, look: Look, detail: impl Into<String>) -> Self {
        Self { look, detail: detail.into(), ..self }
    }

    fn fits(&self, wanted: &str) -> bool {
        [&self.name, &self.detail].iter().any(|text| text.to_lowercase().contains(wanted))
    }
}

/// Of these there can be several, so each has a switch and the list stays open.
fn takes_several(act: Act) -> bool {
    matches!(act, Act::Layout | Act::Startup)
}

/// The places of all choices, with those that are on before the others when there are many.
fn in_order(choices: &[Choice]) -> (Vec<usize>, usize) {
    let mut order: Vec<usize> = (0..choices.len()).collect();
    if choices.len() <= MANY {
        return (order, 0);
    }
    order.sort_by_key(|index| !choices[*index].on);
    (order, choices.iter().filter(|choice| choice.on).count())
}

impl Shell {
    /// The choices of a row, and which of them are now.
    pub(super) fn offers(&self, act: Act) -> Vec<Choice> {
        let own = &self.settings;
        let program =
            |app: &App, on: bool| Choice::new(app.name.clone(), on).with(Look::Program(app.icon.clone()), "");
        match act {
            Act::Mode => own.screens.get(own.screen).map_or(Vec::new(), |screen| {
                let modes = screen.modes.iter();
                modes.map(|mode| Choice::new(mode.name(), Some(*mode) == screen.mode)).collect()
            }),
            Act::Output | Act::Input => {
                let look = if act == Act::Input { "microphone" } else { "sound" };
                let devices = own.sound[usize::from(act == Act::Input)].iter();
                devices
                    .map(|device| {
                        Choice::new(device.name.clone(), device.chosen).with(Look::Drawing(look), "")
                    })
                    .collect()
            }
            Act::Layout => {
                let is_on = |code: &str| {
                    own.hands.layouts.iter().any(|layout| layout.split('(').next() == Some(code))
                };
                let layouts = system::known_layouts().into_iter();
                layouts
                    .map(|(code, name)| {
                        let on = is_on(&code);
                        Choice::new(name, on).with(Look::Letters(code.to_uppercase()), "")
                    })
                    .collect()
            }
            Act::Font => {
                let fonts = own.fonts.iter();
                fonts.map(|font| Choice::new(font.clone(), *font == self.style.font)).collect()
            }
            Act::Zone => {
                let zones = system::zones().into_iter();
                let half_days = self.style.half_days;
                zones
                    .map(|zone| {
                        let readable = zone.replace('_', " ");
                        let (region, city) = readable.split_once('/').unwrap_or(("", &readable));
                        let time = system::offset_of(&zone).map_or(String::new(), |offset| {
                            format!("  ·  UTC{}  ·  {}", signed(offset), Now::in_zone(offset).time(half_days))
                        });
                        Choice::new(city.to_string(), zone == own.zone)
                            .with(Look::None, format!("{region}{time}"))
                    })
                    .collect()
            }
            Act::Language => {
                let foreign = self.language.is_foreign();
                let ours = self.own_languages().into_iter().map(|index| {
                    let ((locale, name), english) = (LANGUAGES[index], IN_ENGLISH[index]);
                    let on = !foreign && index == self.language.index;
                    let look = Look::Letters(locale[..2].to_uppercase());
                    Choice::new(name.to_string(), on).with(look, english)
                });
                let others = own.languages.iter().map(|(locale, name, english)| {
                    let code = locale.split(['_', '.', '@']).next().unwrap_or_default();
                    let on = foreign && locale == self.language.locale();
                    Choice::new(name.clone(), on).with(Look::Letters(code.to_uppercase()), english)
                });
                ours.chain(others).collect()
            }
            Act::Startup => self.apps.iter().map(|app| program(app, own.startup.contains(&app.id))).collect(),
            Act::Key(index) => {
                let now = &own.hands.keys[index];
                let none = Choice::new(self.name(Word::Nothing), now.is_empty());
                std::iter::once(none)
                    .chain(self.apps.iter().map(|app| program(app, app.id == *now)))
                    .collect()
            }
            Act::Opener(kind) => own.openers.get(kind).map_or(Vec::new(), |(now, all)| {
                let known =
                    |id: &String| self.apps.iter().find(|app| app.id == id.trim_end_matches(".desktop"));
                all.iter()
                    .map(|id| {
                        let on = Some(id) == now.as_ref();
                        known(id).map_or_else(|| Choice::new(self.app_name(id), on), |app| program(app, on))
                    })
                    .collect()
            }),
            _ => Vec::new(),
        }
    }

    /// The places in `LANGUAGES` that can be chosen. Without the system nobody can build another one.
    pub(super) fn own_languages(&self) -> Vec<usize> {
        let is_there = |index: &usize| {
            self.whole || *index == self.language.index || self.settings.built.contains(index)
        };
        (0..LANGUAGES.len()).filter(is_there).collect()
    }

    /// The list on the screen. The languages are a page that is nothing else.
    pub(super) fn open_list(&self) -> Option<Act> {
        self.settings.list.or((self.settings.page == Page::Language).then_some(Act::Language))
    }

    /// Puts the choices together when a list opens. Reading the names of all places at every picture
    /// would be too much; one that opens again reads them anew, because they may have changed.
    pub(super) fn follow_list(&mut self) {
        let now = self.open_list().map(|act| (act, self.language.index, self.settings.screen));
        let before = std::mem::replace(&mut self.settings.listed, now);
        if before == now {
            return;
        }
        self.choices_now = now.map_or(Vec::new(), |(act, ..)| self.offers(act));
        self.settings.order = in_order(&self.choices_now);
        // One that only reads its choices anew keeps what somebody types.
        let act = |list: Option<(Act, usize, usize)>| list.map(|(act, ..)| act);
        if act(before) != act(now) {
            self.settings.filter.clear();
            self.settings.is_new = true;
        }
    }

    pub(super) fn show_list(&mut self, ui: &mut Ui, area: Rect, act: Act) {
        let mut area = area;
        if self.choices_now.len() > MANY {
            let place = rect(area.min.x, area.min.y, area.width() - 10.0, 36.0);
            let hint = self.say(Word::Find);
            ui.at(Id::new("filter"), place, |ui| {
                ui.surface.glass = true;
                let field = TextField::new(hint, &mut self.settings.filter).search().width(place.width());
                let field = ui.add(field);
                if std::mem::take(&mut self.settings.is_new) {
                    ui.ctx.set_focus(Some(field.id));
                }
            });
            area.min.y += 48.0;
        }
        if act == Act::Language {
            let note = rect(area.min.x, area.max.y - 34.0, area.width(), 34.0);
            let quiet = ui.surface.secondary();
            self.write(ui, note, self.say(Word::AfterLogin), TextStyle::new(12.0).max_lines(2), quiet);
            area.max.y = note.min.y - 6.0;
        }
        let wanted = self.settings.filter.trim().to_lowercase();
        let (order, first) = self.settings.order.clone();
        let fits = |index: &usize| self.choices_now.get(*index).is_some_and(|choice| choice.fits(&wanted));
        let (chosen, others) = order.split_at(first.min(order.len()));
        let cards = [chosen, others].map(|part| part.iter().copied().filter(fits).collect::<Vec<_>>());
        let height = |count: usize| if count == 0 { 0.0 } else { LINE * count as f32 + GAP };
        let all = cards.iter().map(|card| height(card.len())).sum::<f32>();
        let mut clicked = None;
        ui.at(Id::new(("list", self.settings.page as usize)), area, |ui| {
            Scroll::vertical().height(area.height()).show(ui, |ui| {
                let place = ui.allocate(vec2(ui.available_width(), all.max(LINE)));
                let place = rect(place.min.x, place.min.y, place.width() - 10.0, place.height());
                if all == 0.0 {
                    let quiet = ui.surface.secondary();
                    let line = rect(place.min.x, place.min.y, place.width(), LINE);
                    write(ui, line, self.say(Word::NothingFound), TextStyle::new(13.5), quiet, 0.5);
                }
                let mut top = place.min.y;
                for card in cards.iter().filter(|card| !card.is_empty()) {
                    let ground = rect(place.min.x, top, place.width(), LINE * card.len() as f32);
                    let color = ui.surface.fill().fade(0.5);
                    ui.painter().fill(ground, 14.0, color);
                    for (row, index) in card.iter().enumerate() {
                        let line = rect(ground.min.x, top + LINE * row as f32, ground.width(), LINE);
                        if line.max.y < ui.clip().min.y || line.min.y > ui.clip().max.y {
                            continue;
                        }
                        if self.show_choice(ui, line, *index, row > 0, takes_several(act)) {
                            clicked = Some(*index);
                        }
                    }
                    top = ground.max.y + GAP;
                }
            });
        });
        if let Some(index) = clicked {
            self.act(act, index);
            if !takes_several(act) {
                self.settings.list = None;
            }
            self.choices_now = self.offers(act);
        }
    }

    fn show_choice(&self, ui: &mut Ui, line: Rect, index: usize, below: bool, several: bool) -> bool {
        let choice = &self.choices_now[index];
        if below {
            let color = ui.surface.separator();
            let ends = [line.min.x + 16.0, line.max.x - 16.0].map(|x| vec2(x, line.min.y));
            ui.painter().line(ends[0], ends[1], 1.0, color);
        }
        let r = spot(ui, ("choice", index), line.shrink(3.0), false);
        let color = ui.surface.text();
        let mut start = 16.0;
        let sign = self.turn(line, rect(line.min.x + 14.0, line.min.y + 9.0, 30.0, 30.0));
        match &choice.look {
            Look::None => {}
            Look::Program(icon) => {
                if let Some(icon) = icon.as_deref().and_then(|path| picture(ui, path)) {
                    ui.painter().image(sign, 0.0, icon);
                }
            }
            Look::Drawing(name) => show_drawing(ui, sign, name),
            Look::Letters(letters) => show_letters(ui, sign, letters, self.tint()),
        }
        if !matches!(choice.look, Look::None) {
            start = 58.0;
        }
        let mut end = 16.0;
        if several {
            let place = self.turn(line, rect(line.max.x - 58.0, line.center().y - 12.0, 44.0, 24.0));
            self.show_switch(ui, r.id, place, choice.on);
            end = 72.0;
        } else if choice.on {
            let place = self.turn(line, rect(line.max.x - 40.0, line.center().y - 11.0, 22.0, 22.0));
            show_check(ui, place);
            end = 52.0;
        }
        let room = line.width() - start - end;
        let half = if choice.detail.is_empty() { room } else { room * 0.55 };
        let text = self.turn(line, rect(line.min.x + start, line.min.y, half, line.height()));
        let weight = if choice.on { Weight::Bold } else { Weight::Regular };
        self.write(ui, text, &choice.name, TextStyle::new(13.5).weight(weight).max_lines(1), color);
        if !choice.detail.is_empty() {
            let place = rect(line.min.x + start + half, line.min.y, room - half, line.height());
            self.state_of(ui, self.turn(line, place), &choice.detail);
        }
        r.clicked
    }

    // ---- The date

    pub(super) fn form(&self, act: Act) -> &str {
        if act == Act::DateForm { &self.style.date } else { &self.style.bar_form }
    }

    pub(super) fn set_form(&mut self, act: Act, form: String) {
        *(if act == Act::DateForm { &mut self.style.date } else { &mut self.style.bar_form }) = form;
        self.style.keep();
    }

    /// The date as it will look, forms that are ready, and the parts of one's own.
    pub(super) fn form_cards(&self, act: Act) -> Vec<Card> {
        let now = Now::read();
        let built = Built::read(self.form(act), &self.language);
        // A button shows what the date becomes with it.
        let sample = |change: Built| now.date(&change.form(&self.language), &self.language);
        let bare = Built { weekday: 0, year: 0, ..built };
        let day = [self.language.day(now.weekday()), self.language.long_day(now.weekday())];
        let days = std::iter::once(self.say(Word::Hidden)).chain(day);
        let weekday = days.enumerate().map(|(way, text)| (text.to_string(), way == built.weekday));
        let month = |month| (now.date(["M", "MMM", "MMMM"][month], &self.language), month == built.month);
        let year = |year| {
            let text = if year == 0 {
                self.name(Word::Hidden)
            } else {
                now.date(["", "yy", "yyyy"][year], &self.language)
            };
            (text, year == built.year)
        };
        let order = |order| (sample(Built { order, year: 1, ..bare }), order == built.order);
        let sign = |sign| (sample(Built { sign, ..bare }), sign == built.sign);
        let parts = vec![
            Row::Pick(Word::PartWeekday, weekday.collect(), Act::FormPart(0)),
            Row::Pick(Word::PartMonth, [0, 1, 2].map(month).to_vec(), Act::FormPart(1)),
            Row::Pick(Word::PartYear, [0, 1, 2].map(year).to_vec(), Act::FormPart(2)),
            Row::Pick(Word::PartOrder, [0, 1, 2].map(order).to_vec(), Act::FormPart(3)),
            Row::Pick(
                Word::PartSign,
                std::array::from_fn::<_, { SIGNS.len() }, _>(sign).to_vec(),
                Act::FormPart(4),
            ),
            Row::Switch(Word::PartZero, built.zero, Act::FormPart(5)),
        ];
        vec![
            Card { rows: vec![Row::DatePreview], note: None },
            Card { rows: vec![Row::Forms(act)], note: None },
            Card { rows: parts, note: None },
        ]
    }

    pub(super) fn set_form_part(&mut self, part: u8, index: usize) {
        let Some(act) = self.settings.list else { return };
        let mut built = Built::read(self.form(act), &self.language);
        match part {
            0 => built.weekday = index,
            1 => built.month = index,
            2 => built.year = index,
            3 => built.order = index,
            4 => built.sign = index,
            _ => built.zero = !built.zero,
        }
        self.set_form(act, built.form(&self.language));
    }

    /// The corner of the desktop, small, with the clock and the end of the bar.
    pub(super) fn date_preview(&self, ui: &mut Ui, area: Rect) {
        let dark = self.dark;
        let usual = if dark { "undora-dark" } else { "undora-light" };
        let chosen = self.style.picture.as_ref().and_then(|path| path.file_stem()?.to_str());
        let name = PAPERS.into_iter().find(|name| Some(*name) == chosen).unwrap_or(usual);
        if let Some(color) = self.style.ground {
            ui.painter().fill(area, 14.0, Color::hex(color));
        } else if let Some(paper) =
            picture(ui, &Path::new("/usr/share/undora/papers").join(format!("{name}.png")))
        {
            // The lower right part, as wide as it is here.
            let high = 0.62 * area.height() / area.width() * 16.0 / 9.0;
            let part = rect(0.38, 1.0 - high, 0.62, high);
            ui.painter().image_part(area, 14.0, paper, part, Color::WHITE);
        }
        // Everything is as large as on the desktop, and drawn in the same way.
        let zone = rect(area.min.x + MARGIN, 0.0, area.width() - 2.0 * MARGIN, BAR);
        let top = if self.style.bar_above { area.min.y + MARGIN } else { area.max.y - MARGIN - BAR };
        let bar = rect(zone.min.x, top, zone.width(), BAR);
        let corners = self.style.corners as f32 * 4.0 / 3.0;
        ui.painter().shadow(bar, corners, 10.0, Color::BLACK.fade(0.18));
        ui.painter().fill(bar, corners, crate::look::ground(dark).fade(self.style.solid as f32 / 100.0));
        self.small_bar(ui, Rect::from_min_max(bar.min + vec2(8.0, 6.0), bar.max - vec2(8.0, 6.0)));
        if self.style.clock {
            let top = if self.style.bar_above { bar.max.y } else { area.min.y };
            self.write_clock(ui, rect(area.min.x, top + 6.0, area.width(), 112.0), self.bright);
        }
        let now = Now::read();
        ui.ctx.request_repaint_after(if self.style.seconds { Now::rest_of_second() } else { now.rest() });
    }

    /// The bar as it is, but nothing on it can be clicked.
    fn small_bar(&self, ui: &mut Ui, area: Rect) {
        let texts = self.bar_clock(ui.ctx.screen().width().max(1200.0));
        let status = self.width_of_status(ui, &texts);
        let at = |left: f32, size: f32| {
            let center = vec2(area.min.x + left, area.center().y);
            self.turn(area, Rect::from_center_size(center, Vec2::splat(size)))
        };
        if let Some(logo) = picture(ui, Path::new("/usr/share/undora/logo/undora-64.png")) {
            ui.painter().image(at(24.0, 32.0), 0.0, logo);
        }
        show_drawing(ui, at(74.0, 30.0), "overview");
        let (line, color) = (at(104.0, 26.0), ui.surface.separator());
        let middle = line.center().x;
        ui.painter().line(vec2(middle, line.min.y), vec2(middle, line.max.y), 1.0, color);
        let free = area.width() - 114.0 - status;
        let count = self.known(&self.pins).count().min((free / 48.0).max(1.0) as usize);
        let wide = 48.0 * count as f32;
        let left = if self.style.bar_middle { middle_of(area.width(), wide, free) } else { 112.0 };
        for (index, app) in self.known(&self.pins).take(count).enumerate() {
            show_icon(ui, at(left + 22.0 + 48.0 * index as f32, 30.0), app);
        }
        let place = rect(area.max.x - status, area.min.y, status, area.height());
        self.show_status(ui, self.turn(area, place), &texts);
    }

    /// Forms that are ready, two beside each other.
    pub(super) fn forms(&mut self, ui: &mut Ui, area: Rect, act: Act) {
        let (now, color) = (Now::read(), ui.surface.text());
        let width = (area.width() - BETWEEN) / 2.0;
        for (index, form) in dates::FORMS.into_iter().enumerate() {
            let corner = vec2((width + BETWEEN) * (index % 2) as f32, (FORM + BETWEEN) * (index / 2) as f32);
            let place = rect(area.min.x + corner.x, area.min.y + corner.y, width, FORM);
            let place = self.turn(area, place);
            let r = spot(ui, ("form", index), place, true);
            if self.form(act) == form {
                let (accent, tint) = (ui.ctx.theme.accent, self.tint());
                ui.painter().fill(place, 12.0, tint);
                ui.painter().stroke(place.shrink(1.0), 12.0, 2.0, accent);
                show_check(
                    ui,
                    self.turn(place, rect(place.max.x - 34.0, place.center().y - 11.0, 22.0, 22.0)),
                );
            }
            let text = self.turn(place, rect(place.min.x + 16.0, place.min.y, width - 56.0, FORM));
            let style = TextStyle::new(14.0).max_lines(1);
            self.write(ui, text, &now.date(form, &self.language), style, color);
            if r.clicked {
                self.set_form(act, form.to_string());
            }
        }
    }

    /// The row of a page that is made here has another height.
    pub(super) fn height_of_forms() -> f32 {
        let lines = dates::FORMS.len().div_ceil(2) as f32;
        lines * (FORM + BETWEEN) - BETWEEN
    }

    pub(super) const PREVIEW: f32 = PREVIEW;
}

/// `+7`, `-3:30` or nothing at the time of Greenwich.
fn signed(offset: i64) -> String {
    let (sign, minutes) = (if offset < 0 { '-' } else { '+' }, offset.abs() / 60);
    match (minutes / 60, minutes % 60) {
        (0, 0) => String::new(),
        (hours, 0) => format!("{sign}{hours}"),
        (hours, minutes) => format!("{sign}{hours}:{minutes:02}"),
    }
}

/// A sign in the accent for what is chosen.
pub(super) fn show_check(ui: &mut Ui, place: Rect) {
    let accent = ui.ctx.theme.accent;
    ui.painter().fill(place, Corners::Capsule, accent);
    ui.painter().icon(place.center(), 13.0, icons::CHECK, accent.contrasting());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::tests::frame;
    use crate::system::Mode;

    fn names(shell: &Shell) -> Vec<&str> {
        shell.choices_now.iter().map(|choice| choice.name.as_str()).collect()
    }

    #[test]
    fn a_list_shows_what_is_so_when_it_opens() {
        let screen = |width: u32| {
            let mode = Mode { size: (width, 1000), rate: 60_000 };
            Screen { on: true, modes: vec![mode], ..Default::default() }
        };
        let mut shell = Shell { screen: (1366, 768), still: true, ..Default::default() };
        shell.settings.screens = vec![screen(1111), screen(2222)];
        shell.settings.page = Page::Display;
        shell.settings.list = Some(Act::Mode);
        let mut ctx = Context::default();
        frame(&mut shell, &mut ctx, View::Settings, Vec::new());
        assert!(names(&shell)[0].starts_with("1111"));
        // The same list for another screen.
        shell.settings.list = None;
        frame(&mut shell, &mut ctx, View::Settings, Vec::new());
        (shell.settings.screen, shell.settings.list) = (1, Some(Act::Mode));
        frame(&mut shell, &mut ctx, View::Settings, Vec::new());
        assert!(names(&shell)[0].starts_with("2222"));
        // And for this one, after the system has found another mode of it.
        shell.end_settings();
        shell.settings.screens = vec![screen(1111), screen(3333)];
        shell.settings.list = Some(Act::Mode);
        frame(&mut shell, &mut ctx, View::Settings, Vec::new());
        assert!(names(&shell)[0].starts_with("3333"));
    }

    #[test]
    fn what_is_chosen_comes_first_in_a_long_list() {
        let list = |count: usize, on: &[usize]| -> Vec<Choice> {
            (0..count).map(|index| Choice::new(index.to_string(), on.contains(&index))).collect()
        };
        assert_eq!(in_order(&list(4, &[2])), (vec![0, 1, 2, 3], 0));
        let (order, first) = in_order(&list(12, &[3, 7]));
        assert_eq!((order[..4].to_vec(), first, order.len()), (vec![3, 7, 0, 1], 2, 12));
    }

    #[test]
    fn a_choice_is_found_by_everything_it_says() {
        let choice = Choice::new("Bangkok".to_string(), false).with(Look::None, "Asia  ·  UTC+7");
        assert!(["bang", "asia", "utc+7", ""].iter().all(|wanted| choice.fits(wanted)));
        assert!(!choice.fits("london"));
        assert_eq!([signed(25_200), signed(-12_600), signed(0)], ["+7", "-3:30", ""]);
    }
}
