//! Hears when the clock jumps: after sleep, and when somebody or the network sets it. The bar waits for
//! the next minute with a clock that stands still while the computer sleeps, so it would be late.

use rustix::fd::OwnedFd;
use rustix::io::Errno;
use rustix::time::{
    Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags, Timespec, timerfd_create, timerfd_settime,
};

pub(super) struct Wake(OwnedFd);

impl Wake {
    pub(super) fn new() -> rustix::io::Result<Self> {
        let wake = Self(timerfd_create(
            TimerfdClockId::Realtime,
            TimerfdFlags::NONBLOCK.union(TimerfdFlags::CLOEXEC),
        )?);
        wake.wait()?;
        Ok(wake)
    }

    /// The timer itself never ends. The kernel cancels it when the clock jumps.
    fn wait(&self) -> rustix::io::Result<()> {
        let never = Timespec { tv_sec: i64::from(u32::MAX), tv_nsec: 0 };
        let time = Itimerspec { it_interval: Timespec { tv_sec: 0, tv_nsec: 0 }, it_value: never };
        let flags = TimerfdTimerFlags::ABSTIME.union(TimerfdTimerFlags::CANCEL_ON_SET);
        timerfd_settime(&self.0, flags, &time).map(|_| ())
    }

    pub(super) fn file(&self) -> &OwnedFd {
        &self.0
    }

    /// Whether the clock has jumped since the last time.
    pub(super) fn has_jumped(&self) -> bool {
        let has_jumped = rustix::io::read(&self.0, &mut [0; 8]) == Err(Errno::CANCELED);
        if has_jumped && let Err(error) = self.wait() {
            eprintln!("the clock can be late after sleep: {error}");
        }
        has_jumped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clock_that_goes_on_does_not_jump() {
        let wake = Wake::new().unwrap();
        assert!(!wake.has_jumped() && !wake.has_jumped());
    }
}
