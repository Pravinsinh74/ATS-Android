//! Device glue: `winit` key events and `gilrs` gamepads as mapper sources.
//!
//! Key sources are named by the `Debug` form of `winit::keyboard::KeyCode`
//! (`KeyW`, `ArrowLeft`, `Space`), pad sources by the `Debug` form of the
//! `gilrs` `Button` and `Axis` variants listed below.

use gilrs::{Axis, Button, Gilrs};
use winit::event::{ElementState, KeyEvent};
use winit::keyboard::PhysicalKey;

use crate::{AxisDevice, InputMapper, SourceKind};

impl InputMapper {
    /// Feeds a `winit` keyboard event (`WindowEvent::KeyboardInput`). Key
    /// repeats are ignored. Formats the key name on the stack: no allocation.
    pub fn key_event(&mut self, event: &KeyEvent) {
        use std::fmt::Write;
        if event.repeat {
            return;
        }
        let PhysicalKey::Code(code) = event.physical_key else { return };
        let mut name = StackName::default();
        if write!(name, "{code:?}").is_ok() {
            self.set_source(SourceKind::Key, name.as_str(), if event.state == ElementState::Pressed { 1.0 } else { 0.0 });
        }
    }
}

/// A short string on the stack.
#[derive(Default)]
struct StackName {
    bytes: [u8; 32],
    len: usize,
}

impl StackName {
    fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
    }
}

impl std::fmt::Write for StackName {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let end = self.len + s.len();
        self.bytes.get_mut(self.len..end).ok_or(std::fmt::Error)?.copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

const BUTTONS: [(&str, Button); 17] = [
    ("South", Button::South),
    ("East", Button::East),
    ("North", Button::North),
    ("West", Button::West),
    ("LeftTrigger", Button::LeftTrigger),
    ("LeftTrigger2", Button::LeftTrigger2),
    ("RightTrigger", Button::RightTrigger),
    ("RightTrigger2", Button::RightTrigger2),
    ("Select", Button::Select),
    ("Start", Button::Start),
    ("Mode", Button::Mode),
    ("LeftThumb", Button::LeftThumb),
    ("RightThumb", Button::RightThumb),
    ("DPadUp", Button::DPadUp),
    ("DPadDown", Button::DPadDown),
    ("DPadLeft", Button::DPadLeft),
    ("DPadRight", Button::DPadRight),
];

const AXES: [(&str, Axis); 6] = [
    ("LeftStickX", Axis::LeftStickX),
    ("LeftStickY", Axis::LeftStickY),
    ("LeftZ", Axis::LeftZ),
    ("RightStickX", Axis::RightStickX),
    ("RightStickY", Axis::RightStickY),
    ("RightZ", Axis::RightZ),
];

/// Every connected gamepad, through `gilrs`. The pad with the largest value
/// wins each source, so any connected pad can drive.
pub struct Gamepads {
    gilrs: Gilrs,
}

impl Gamepads {
    pub fn new() -> anyhow::Result<Self> {
        Ok(Gamepads { gilrs: Gilrs::new().map_err(|e| anyhow::anyhow!("gamepad input: {e}"))? })
    }

    /// Connected pads right now.
    pub fn connected(&self) -> usize {
        self.gilrs.gamepads().count()
    }
}

impl AxisDevice for Gamepads {
    fn poll(&mut self, sink: &mut dyn FnMut(SourceKind, &str, f32)) {
        while self.gilrs.next_event().is_some() {}
        for (name, button) in BUTTONS {
            let v = self.gilrs.gamepads().map(|(_, pad)| pad.button_data(button).map_or(0.0, |d| d.value())).fold(0.0f32, f32::max);
            sink(SourceKind::Pad, name, v);
        }
        for (name, axis) in AXES {
            let v = self.gilrs.gamepads().map(|(_, pad)| pad.value(axis)).fold(0.0f32, |a, b| if b.abs() > a.abs() { b } else { a });
            sink(SourceKind::Pad, name, v);
        }
    }
}
