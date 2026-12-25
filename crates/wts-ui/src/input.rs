//! winit window events to egui events. Small on purpose: the menus need the pointer, the wheel, text
//! and the editing keys, not clipboard, IME or touch.

use egui::{Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, RawInput, Rect, Vec2};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};

#[derive(Default)]
pub struct InputState {
    /// Cursor in window pixels.
    cursor: Option<[f32; 2]>,
    mods: Modifiers,
    time: f64,
    /// Events since the last frame, pointer positions still in pixels.
    events: Vec<Pending>,
}

enum Pending {
    Ready(Event),
    Move([f32; 2]),
    Button([f32; 2], PointerButton, bool),
    Wheel(Vec2, MouseWheelUnit),
    Leave,
}

fn key_of(code: KeyCode) -> Option<Key> {
    use KeyCode as K;
    Some(match code {
        K::ArrowDown => Key::ArrowDown,
        K::ArrowLeft => Key::ArrowLeft,
        K::ArrowRight => Key::ArrowRight,
        K::ArrowUp => Key::ArrowUp,
        K::Escape => Key::Escape,
        K::Tab => Key::Tab,
        K::Backspace => Key::Backspace,
        K::Enter | K::NumpadEnter => Key::Enter,
        K::Space => Key::Space,
        K::Delete => Key::Delete,
        K::Home => Key::Home,
        K::End => Key::End,
        K::PageUp => Key::PageUp,
        K::PageDown => Key::PageDown,
        K::KeyA => Key::A,
        K::KeyC => Key::C,
        K::KeyV => Key::V,
        K::KeyX => Key::X,
        K::KeyZ => Key::Z,
        _ => return None,
    })
}

impl InputState {
    /// While the UI is hidden: keep the modifiers and the cursor position current (no events queued), so a
    /// Ctrl released or a mouse moved with the menu closed is right when it opens again.
    pub fn track(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::CursorMoved { position, .. } => self.cursor = Some([position.x as f32, position.y as f32]),
            WindowEvent::CursorLeft { .. } => self.cursor = None,
            WindowEvent::ModifiersChanged(m) => {
                let s: ModifiersState = m.state();
                self.mods = Modifiers { alt: s.alt_key(), ctrl: s.control_key(), shift: s.shift_key(), mac_cmd: false, command: s.control_key() };
            }
            _ => {}
        }
    }

    pub fn feed(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                let p = [position.x as f32, position.y as f32];
                self.cursor = Some(p);
                self.events.push(Pending::Move(p));
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor = None;
                self.events.push(Pending::Leave);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let b = match button {
                    MouseButton::Left => PointerButton::Primary,
                    MouseButton::Right => PointerButton::Secondary,
                    MouseButton::Middle => PointerButton::Middle,
                    _ => return,
                };
                if let Some(p) = self.cursor {
                    self.events.push(Pending::Button(p, b, *state == ElementState::Pressed));
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (v, unit) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (Vec2::new(*x, *y), MouseWheelUnit::Line),
                    MouseScrollDelta::PixelDelta(p) => (Vec2::new(p.x as f32, p.y as f32), MouseWheelUnit::Point),
                };
                self.events.push(Pending::Wheel(v, unit));
            }
            WindowEvent::ModifiersChanged(m) => {
                let s: ModifiersState = m.state();
                self.mods = Modifiers { alt: s.alt_key(), ctrl: s.control_key(), shift: s.shift_key(), mac_cmd: false, command: s.control_key() };
                self.events.push(Pending::Ready(Event::ModifiersChanged(self.mods)));
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state == ElementState::Pressed;
                if let PhysicalKey::Code(code) = event.physical_key
                    && let Some(key) = key_of(code)
                {
                    self.events.push(Pending::Ready(Event::Key { key, physical_key: Some(key), pressed, repeat: event.repeat, modifiers: self.mods }));
                }
                if pressed
                    && !self.mods.ctrl
                    && let Some(t) = &event.text
                    && t.chars().all(|c| !c.is_control())
                    && !t.is_empty()
                {
                    self.events.push(Pending::Ready(Event::Text(t.to_string())));
                }
            }
            _ => {}
        }
    }

    /// The frame's raw input for a window of `window` pixels at `ppp` pixels per point.
    pub fn raw(&mut self, window: (u32, u32), ppp: f32, dt: f32) -> RawInput {
        self.time += f64::from(dt);
        let pt = |p: [f32; 2]| Pos2::new(p[0] / ppp, p[1] / ppp);
        let mut events = Vec::with_capacity(self.events.len() + 1);
        for e in self.events.drain(..) {
            events.push(match e {
                Pending::Ready(e) => e,
                Pending::Move(p) => Event::PointerMoved(pt(p)),
                Pending::Button(p, button, pressed) => Event::PointerButton { pos: pt(p), button, pressed, modifiers: self.mods },
                Pending::Wheel(delta, unit) => Event::MouseWheel { unit, delta, source: egui::MouseWheelSource::Unknown, phase: egui::TouchPhase::Move, modifiers: self.mods },
                Pending::Leave => Event::PointerGone,
            });
        }
        let mut raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(window.0 as f32 / ppp, window.1 as f32 / ppp))), time: Some(self.time), predicted_dt: dt.max(1e-4), events, focused: true, ..Default::default() };
        raw.max_texture_side = Some(4096);
        raw.viewports.entry(raw.viewport_id).or_default().native_pixels_per_point = Some(ppp);
        raw
    }
}
