//! Keys and the pointer, on their way from the outer session to the programs.

use crate::compositor::Compositor;
use smithay::backend::input::{
    AbsolutePositionEvent, Axis, ButtonState, Event, InputBackend, InputEvent, KeyState, KeyboardKeyEvent,
    Keycode, PointerAxisEvent, PointerButtonEvent,
};
use smithay::input::keyboard::FilterResult;
use smithay::input::pointer::{AxisFrame, ButtonEvent, MotionEvent};
use smithay::utils::{Logical, Point, SERIAL_COUNTER};

/// How far a program scrolls for one step of a wheel. A step counts 120.
const STEP: f64 = 15.0;

impl Compositor {
    pub fn input<I: InputBackend>(&mut self, event: InputEvent<I>) {
        match event {
            InputEvent::Keyboard { event } => self.key(event.key_code(), event.state(), event.time_msec()),
            InputEvent::PointerMotionAbsolute { event } => {
                if let Some(screen) = self.space.output_geometry(&self.output) {
                    self.point(event.position_transformed(screen.size), event.time_msec());
                }
            }
            InputEvent::PointerButton { event } => {
                self.button(event.button_code(), event.state(), event.time_msec());
            }
            InputEvent::PointerAxis { event } => {
                let mut frame = AxisFrame::new(event.time_msec()).source(event.source());
                for axis in [Axis::Horizontal, Axis::Vertical] {
                    let steps = event.amount_v120(axis);
                    if let Some(way) = way(event.amount(axis), steps) {
                        frame = frame.value(axis, way);
                    }
                    if let Some(steps) = steps.filter(|steps| *steps != 0.0) {
                        frame = frame.v120(axis, steps as i32);
                    }
                }
                self.scroll(frame);
            }
            _ => {}
        }
    }

    pub fn key(&mut self, key: Keycode, state: KeyState, time: u32) {
        let Some(keyboard) = self.seat.get_keyboard() else { return };
        let serial = SERIAL_COUNTER.next_serial();
        // The place for our own keys, such as the Windows key: they would not be forwarded.
        keyboard.input::<(), _>(self, key, state, serial, time, |_, _, _| FilterResult::Forward);
    }

    pub fn point(&mut self, location: Point<f64, Logical>, time: u32) {
        let Some(pointer) = self.seat.get_pointer() else { return };
        let below = self.surface_at(location);
        let serial = SERIAL_COUNTER.next_serial();
        pointer.motion(self, below, &MotionEvent { location, serial, time });
        pointer.frame(self);
    }

    pub fn button(&mut self, button: u32, state: ButtonState, time: u32) {
        let Some(pointer) = self.seat.get_pointer() else { return };
        let serial = SERIAL_COUNTER.next_serial();
        pointer.button(self, &ButtonEvent { button, state, serial, time });
        pointer.frame(self);
    }

    fn scroll(&mut self, frame: AxisFrame) {
        let Some(pointer) = self.seat.get_pointer() else { return };
        pointer.axis(self, frame);
        pointer.frame(self);
    }
}

/// How far to scroll: a touchpad says it itself, a wheel only counts its steps.
fn way(amount: Option<f64>, steps: Option<f64>) -> Option<f64> {
    amount.or(steps.map(|steps| steps / 120.0 * STEP)).filter(|way| *way != 0.0)
}

#[cfg(test)]
mod tests {
    use super::way;

    #[test]
    fn a_wheel_scrolls_by_steps_and_a_touchpad_by_its_own_measure() {
        assert_eq!(way(None, Some(120.0)), Some(15.0));
        assert_eq!(way(None, Some(-60.0)), Some(-7.5));
        assert_eq!(way(Some(3.5), None), Some(3.5));
        assert_eq!(way(Some(0.0), None), None);
        assert_eq!(way(None, None), None);
    }
}
