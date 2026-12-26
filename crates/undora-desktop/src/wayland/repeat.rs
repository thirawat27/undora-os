//! A key that is held comes again and again. The compositor only says how often.

use super::*;

/// How a held key comes again.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rhythm {
    /// Before the first time.
    delay: Duration,
    /// Between two; without one no key comes again.
    pause: Option<Duration>,
}

impl Default for Rhythm {
    fn default() -> Self {
        Self::new(25, 600)
    }
}

impl Rhythm {
    /// How often in a second, and after how many thousandths of one.
    pub(super) fn new(rate: i32, delay: i32) -> Self {
        let pause = u32::try_from(rate).ok().filter(|rate| *rate > 0);
        Self {
            delay: Duration::from_millis(delay.max(0) as u64),
            pause: pause.map(|rate| Duration::from_secs(1) / rate),
        }
    }
}

/// The key that is held, by its code in the kernel.
#[derive(Clone, Copy, Debug)]
pub(super) struct Held {
    code: u32,
    /// What was open when it was pressed. The next view does not get the rest of it.
    view: Option<View>,
    pub(super) due: Instant,
}

impl Held {
    pub(super) fn new(code: u32, view: Option<View>, rhythm: Rhythm, now: Instant) -> Option<Self> {
        rhythm.pause.map(|_| Self { code, view, due: now + rhythm.delay })
    }

    pub(super) fn is(&self, code: u32) -> bool {
        self.code == code
    }

    /// The key, if it comes again now. After a long picture it does not catch up: that would go on
    /// after the hand is gone.
    pub(super) fn again(&mut self, rhythm: Rhythm, now: Instant) -> Option<u32> {
        let pause = rhythm.pause.filter(|_| self.due <= now)?;
        self.due = (self.due + pause).max(now);
        Some(self.code)
    }
}

impl Desktop {
    /// Types the key that is held again when its time has come.
    pub(super) fn repeat(&mut self) {
        self.held = self.held.filter(|held| held.view == self.shell.open);
        let code = self.held.as_mut().and_then(|held| held.again(self.rhythm, Instant::now()));
        if let Some(code) = code {
            self.press(code, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_key_comes_again() {
        let start = Instant::now();
        let at = |time: u64| start + Duration::from_millis(time);
        let rhythm = Rhythm::new(20, 500);
        let mut held = Held::new(30, None, rhythm, start).unwrap();
        let mut again = |time: u64| held.again(rhythm, at(time));
        assert_eq!([again(499), again(500), again(501), again(550)], [None, Some(30), None, Some(30)]);
        // Once after a long time, and then as before.
        assert_eq!([again(2000), again(2001), again(2049)], [Some(30), Some(30), None]);
    }

    #[test]
    fn keys_can_be_told_not_to_come_again() {
        assert!(Held::new(30, None, Rhythm::new(0, 500), Instant::now()).is_none());
    }
}
