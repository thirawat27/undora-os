//! What an AI may do on this computer now, as the service of `undora` says it, and the sign for it.

use super::settings::Page;
use super::*;
use std::f32::consts::TAU;

const LEVEL: &str = "/run/undora/level.json";
/// The names of the levels in the service, from the least to the most.
pub(super) const LEVELS: [&str; 3] = ["ask", "helper", "automatic"];

/// A place in `LEVELS`, and until when it holds, in seconds since 1970.
pub(super) fn level() -> (usize, u64) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |now| now.as_secs());
    std::fs::read_to_string(LEVEL).ok().and_then(|text| read_level(&text, now)).unwrap_or_default()
}

fn read_level(text: &str, now: u64) -> Option<(usize, u64)> {
    let all: serde_json::Value = serde_json::from_str(text).ok()?;
    let level = LEVELS.iter().position(|name| all["level"] == *name)?;
    // The service does not write again when the time is over.
    let until = all["until"].as_u64().filter(|until| *until > now)?;
    Some((level, until))
}

/// Something that an AI works on, which the person has allowed.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Task {
    pub goal: String,
    pub steps: Vec<String>,
    /// Counted from 0.
    pub step: usize,
    note: String,
}

/// The one that goes on now, as `undora ai serve` writes it.
pub(super) fn task() -> Option<Task> {
    let place = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("undora-task.json");
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |now| now.as_secs());
    let (task, process) = read_task(&std::fs::read_to_string(place).ok()?, now)?;
    // A program that was ended cannot take its task away.
    Path::new(&format!("/proc/{process}")).exists().then_some(task)
}

fn read_task(text: &str, now: u64) -> Option<(Task, u64)> {
    let all: serde_json::Value = serde_json::from_str(text).ok()?;
    let text = |value: &serde_json::Value| value.as_str().unwrap_or_default().to_string();
    let steps: Vec<String> = all["steps"].as_array()?.iter().map(text).collect();
    all["until"].as_u64().filter(|until| *until > now)?;
    let step = (all["step"].as_u64()? as usize).clamp(1, steps.len().max(1)) - 1;
    Some((Task { goal: text(&all["goal"]), steps, step, note: text(&all["note"]) }, all["process"].as_u64()?))
}

impl Task {
    /// What happens right now.
    fn now(&self) -> &str {
        let step = self.steps.get(self.step).map_or("", String::as_str);
        if self.note.is_empty() { step } else { &self.note }
    }
}

/// The room of the sign on the bar. A task also says what it does, if the screen is wide enough.
pub(super) fn width(task: Option<&Task>, bar: f32) -> f32 {
    match task {
        Some(_) if bar >= 1000.0 => 232.0,
        Some(_) => 52.0,
        None if level().0 > 0 => 52.0,
        None => 0.0,
    }
}

/// Whether AI programs can ask for something: the service has its socket.
pub(super) fn is_on() -> bool {
    Path::new("/run/undora/ask.sock").exists()
}

/// The last things that an AI did here: what, and when.
pub(super) fn done() -> Vec<(String, String)> {
    let home = || Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/state"));
    let folder = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).or_else(home);
    let text = folder.and_then(|folder| std::fs::read_to_string(folder.join("undora/ai.log")).ok());
    last(&text.unwrap_or_default())
}

/// From lines such as `2026-12-26 21:07<tab>done<tab>open Firefox`, the newest first.
fn last(text: &str) -> Vec<(String, String)> {
    let line = |line: &str| {
        let mut parts = line.splitn(3, '\t');
        let (time, state, what) = (parts.next()?, parts.next()?, parts.next()?);
        let sign = if state == "done" { "✓" } else { "✗" };
        Some((what.to_string(), format!("{} {sign}", time.get(5..).unwrap_or(time))))
    };
    text.lines().rev().filter_map(line).take(5).collect()
}

impl Shell {
    pub fn show_ai_settings(&mut self) {
        if self.open != Some(View::Settings) {
            self.toggle(View::Settings);
        }
        self.turn_to(Page::Ai);
    }

    /// The level has changed. The bar reads it while it is drawn, an open page does not.
    pub fn ai_changed(&mut self) {
        if self.open == Some(View::Settings) && self.settings.is_at(Page::Ai) {
            self.read_settings();
        }
    }

    /// Stands on the bar for as long as an AI may do something without a question. The ring fills with
    /// the steps of its task, or shows how much it may do.
    pub(super) fn show_ai(&mut self, ui: &mut Ui, place: Rect, task: Option<&Task>) {
        let is_open = self.open == Some(View::Settings) && self.settings.is_at(Page::Ai);
        let r = spot(ui, "ai", place, is_open);
        let sign = self.turn(place, rect(place.min.x, place.min.y, BUTTON, BUTTON));
        let part = match task {
            Some(task) => (task.step + 1) as f32 / task.steps.len().max(1) as f32,
            None => level().0 as f32 / 2.0,
        };
        let part = ui.ctx.animate(r.id.with("part"), part, Motion::SMOOTH);
        let (center, accent) = (sign.center(), ui.ctx.theme.accent);
        ui.painter().arc(center, 13.0, 2.5, 0.0, TAU, [accent.alpha(0.3); 2]);
        ui.painter().arc(center, 13.0, 2.5, -TAU / 4.0, TAU * part, [accent; 2]);
        write(ui, sign, "AI", TextStyle::new(10.5).weight(Weight::Bold), ui.surface.text(), 0.5);
        if let Some(task) = task.filter(|_| place.width() > BUTTON * 2.0) {
            let room = place.width() - BUTTON - 10.0;
            let line =
                |top: f32| self.turn(place, rect(place.min.x + BUTTON + 2.0, place.min.y + top, room, 17.0));
            let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
            let count = format!("{}/{}  {}", task.step + 1, task.steps.len(), task.goal);
            self.write(ui, line(5.0), task.now(), TextStyle::new(12.5).max_lines(1), color);
            self.write(ui, line(22.0), &count, TextStyle::new(11.0).max_lines(1), quiet);
        }
        if r.clicked {
            self.show_ai_settings();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_rights_are_shown_until_they_end() {
        let text = r#"{"level":"helper","until":100}"#;
        assert_eq!(read_level(text, 99), Some((1, 100)));
        assert_eq!(read_level(text, 100), None);
        assert_eq!(read_level(r#"{"level":"ask","until":null}"#, 0), None);
        assert_eq!(read_level("nonsense", 0), None);
    }

    #[test]
    fn a_task_says_where_it_is() {
        let text = r#"{"goal":"tidy","steps":["look","move"],"step":2,"note":"","until":9,"process":7}"#;
        let (task, process) = read_task(text, 8).unwrap();
        assert_eq!((task.now(), task.step, process), ("move", 1, 7));
        assert_eq!(read_task(text, 9), None);
        let far = text.replace(":2,", ":99,").replace(r#""note":"""#, r#""note":"a.txt""#);
        assert_eq!(read_task(&far, 0).unwrap().0.now(), "a.txt");
        assert!(read_task(&text.replace(":2,", ":0,"), 0).is_some() && read_task("{}", 0).is_none());
    }

    #[test]
    fn the_newest_stands_first() {
        let text = "2026-12-26 21:07\tdone\topen Firefox\nbroken\n2026-12-27 08:00\tfailed\tmove a\tb\n";
        let wanted = [("move a\tb", "12-27 08:00 ✗"), ("open Firefox", "12-26 21:07 ✓")];
        assert_eq!(last(text), wanted.map(|(what, time)| (what.to_string(), time.to_string())));
        assert_eq!(last(&text.repeat(9)).len(), 5);
    }
}
