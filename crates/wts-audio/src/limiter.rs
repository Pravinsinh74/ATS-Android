//! A look-ahead peak limiter for the stereo master.
//!
//! The output never passes the ceiling, and it gets there without clipping:
//! the signal is delayed by the look-ahead, so the gain is already down when
//! a peak arrives.
//!
//! Per frame:
//! 1. `need` = the gain that would bring this frame to the ceiling (1 when it
//!    is already under).
//! 2. `held` = `need`, but it may only rise slowly (the release).
//! 3. `low` = the smallest `held` of the last N frames.
//! 4. `gain` = the mean of the last N values of `low`.
//! 5. The frame that entered N-1 frames ago leaves, times `gain`.
//!
//! Every `low` inside that mean saw the leaving frame's own `held`, so the
//! mean is at or under what the frame needs: no overshoot. The mean makes the
//! gain move in a straight line over N frames instead of jumping.

/// Look-ahead, seconds.
pub const LOOKAHEAD: f32 = 0.005;
/// Time for the gain to recover most of the way after a peak, seconds.
pub const RELEASE: f32 = 0.15;

pub struct Limiter {
    ceiling: f32,
    n: usize,
    /// Delay line, interleaved stereo, N-1 frames.
    delay: Box<[f32]>,
    delay_at: usize,
    held: f32,
    release: f32,
    /// Sliding minimum over N frames: a queue of (frame number, value) whose values rise.
    queue: Box<[(u64, f32)]>,
    head: usize,
    len: usize,
    frame: u64,
    /// The last N values of `low`, and their sum.
    lows: Box<[f32]>,
    lows_at: usize,
    sum: f64,
}

impl Limiter {
    pub fn new(rate: u32, ceiling: f32) -> Limiter {
        let n = ((LOOKAHEAD * rate as f32) as usize).max(2);
        Limiter {
            ceiling: ceiling.clamp(0.01, 1.0),
            n,
            delay: vec![0.0; (n - 1) * 2].into_boxed_slice(),
            delay_at: 0,
            held: 1.0,
            release: 1.0 - (-1.0 / (RELEASE * rate as f32)).exp(),
            queue: vec![(0, 1.0); n].into_boxed_slice(),
            head: 0,
            len: 0,
            frame: 0,
            lows: vec![1.0; n].into_boxed_slice(),
            lows_at: 0,
            sum: n as f64,
        }
    }

    /// Frames between a sample going in and coming out.
    pub fn delay(&self) -> usize {
        self.n - 1
    }

    /// Limits `buf` (interleaved stereo) in place. Returns the lowest gain used.
    pub fn process(&mut self, buf: &mut [f32]) -> f32 {
        let n = self.n;
        let mut floor = 1.0f32;
        for f in buf.chunks_exact_mut(2) {
            // A value that is not a number must not reach the device or stick in the state.
            let l = if f[0].is_finite() { f[0] } else { 0.0 };
            let r = if f[1].is_finite() { f[1] } else { 0.0 };
            let peak = l.abs().max(r.abs());
            let need = if peak > self.ceiling { self.ceiling / peak } else { 1.0 };
            self.held = need.min(self.held + (1.0 - self.held) * self.release);

            // Sliding minimum: drop queued values that are not below the new one, then the expired front.
            if self.len > 0 && self.queue[self.head].0 + n as u64 <= self.frame {
                self.head = (self.head + 1) % n;
                self.len -= 1;
            }
            while self.len > 0 && self.queue[(self.head + self.len - 1) % n].1 >= self.held {
                self.len -= 1;
            }
            self.queue[(self.head + self.len) % n] = (self.frame, self.held);
            self.len += 1;
            let low = self.queue[self.head].1;
            self.frame += 1;

            self.sum += f64::from(low) - f64::from(self.lows[self.lows_at]);
            self.lows[self.lows_at] = low;
            self.lows_at = (self.lows_at + 1) % n;
            let gain = (self.sum / n as f64) as f32;
            floor = floor.min(gain);

            let (dl, dr) = (self.delay[self.delay_at], self.delay[self.delay_at + 1]);
            self.delay[self.delay_at] = l;
            self.delay[self.delay_at + 1] = r;
            self.delay_at = (self.delay_at + 2) % self.delay.len();
            // The clamp only catches rounding in the last bit.
            f[0] = (dl * gain).clamp(-self.ceiling, self.ceiling);
            f[1] = (dr * gain).clamp(-self.ceiling, self.ceiling);
        }
        floor
    }
}
