//! The programs that are open, remembered so that the next session can open them again.

use super::*;
use std::time::Instant;

/// How long nothing may open or close before. When a session ends, all windows go within a moment,
/// and that is not what the person had open.
const CALM: Duration = Duration::from_secs(5);
const NAME: &str = "last-programs";

/// What was open, and when that is written.
#[derive(Default)]
pub struct Again {
    open: Vec<String>,
    due: Option<Instant>,
}

impl Shell {
    /// Looks whether other programs are open now.
    pub fn follow_programs(&mut self) {
        if !self.style.reopen {
            self.again = Again::default();
            return;
        }
        let open = self.open_programs();
        if open != self.again.open {
            self.again = Again { open, due: Some(Instant::now() + CALM) };
        }
    }

    /// When there is something to write.
    pub fn programs_due(&self) -> Option<Instant> {
        self.again.due
    }

    pub fn keep_programs(&mut self) {
        if self.again.due.take_if(|due| *due <= Instant::now()).is_some() {
            keep(NAME, &self.again.open.iter().map(|id| format!("{id}\n")).collect::<String>());
        }
    }

    /// What was open at the end of the last session, if the person wants it back.
    pub(super) fn last_programs(&self) -> Vec<String> {
        let text = if self.style.reopen { kept(NAME) } else { None };
        text.unwrap_or_default().lines().map(str::to_string).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_calm_moment_is_kept() {
        let mut app = App::unknown("foot", "foot", None);
        app.command = vec!["true".to_string()];
        let window = Window { app: "foot".to_string(), ..Default::default() };
        let mut shell = Shell { apps: vec![app], windows: vec![window], ..Default::default() };
        shell.follow_programs();
        assert!(shell.programs_due().is_none(), "nobody has asked for it");
        shell.style.reopen = true;
        shell.follow_programs();
        let due = shell.programs_due().unwrap();
        // The same programs change nothing, and it is not written too early.
        shell.follow_programs();
        shell.keep_programs();
        assert_eq!(shell.programs_due(), Some(due));
        // Whatever goes at the end of a session starts the wait anew.
        shell.windows.clear();
        shell.follow_programs();
        assert!(shell.programs_due().unwrap() > due && shell.again.open.is_empty());
    }
}
