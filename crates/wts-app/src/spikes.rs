//! Which frames of a run were the longest, and what each spent its time on.
//!
//! The frame loop names its steps with [`section`] (which also feeds the thread report) and
//! slow suspects inside a step with [`part!`](crate::part). [`frame`] closes the frame and keeps
//! the three longest of the run and the three longest after the first second, each with its
//! steps; [`print`] writes them after the run. Fixed tables, no allocation; a few clock reads
//! per frame.
//!
//! Every frame over [`LONG_MS`] is also kept (up to [`LONG_KEEP`], room reserved before the first
//! frame), with each step's wall time and the CPU time the frame thread ran in it, and the GPU's
//! own time for the frame. A step whose CPU time is near its wall time was working; one far
//! below it was blocked or waiting, and the step's name says on what.

use std::cell::RefCell;
use std::time::Instant;

const MAX: usize = 48;
const KEEP: usize = 3;
/// Frames at least this long are all kept, milliseconds.
pub const LONG_MS: f32 = 50.0;

/// The limit in use: [`LONG_MS`], or `OTS_LONG_MS` from the environment for a closer look.
fn long_ms() -> f32 {
    static MS: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *MS.get_or_init(|| std::env::var("OTS_LONG_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(LONG_MS))
}
const LONG_KEEP: usize = 512;

/// Name, wall ms, whether it is a suspect inside a step, CPU cycles of the frame thread.
type Entry = (&'static str, f32, bool, u64);

#[derive(Clone, Copy)]
struct Frame {
    n: u64,
    at: f64,
    ms: f32,
    gpu_ms: f32,
    counted: bool,
    used: usize,
    parts: [Entry; MAX],
}

const NONE: Frame = Frame { n: 0, at: 0.0, ms: 0.0, gpu_ms: 0.0, counted: true, used: 0, parts: [("", 0.0, false, 0); MAX] };

struct State {
    cur: [Entry; MAX],
    used: usize,
    gpu_ms: f32,
    open: Option<(&'static str, Instant, u64)>,
    all: [Frame; KEEP],
    late: [Frame; KEEP],
    long: Vec<Frame>,
    long_missed: u32,
    /// Sum of the GPU times and the number of frames, for the mean.
    gpu_sum: (f64, u64),
    /// Wall clock and machine cycle counter at [`start`], to turn cycles into milliseconds.
    began: Option<(Instant, u64)>,
}

thread_local! {
    static STATE: RefCell<State> = const { RefCell::new(State { cur: [("", 0.0, false, 0); MAX], used: 0, gpu_ms: 0.0, open: None, all: [NONE; KEEP], late: [NONE; KEEP], long: Vec::new(), long_missed: 0, gpu_sum: (0.0, 0), began: None }) };
}

impl State {
    fn add(&mut self, name: &'static str, ms: f32, part: bool, cycles: u64) {
        if let Some(e) = self.cur[..self.used].iter_mut().find(|e| e.0 == name) {
            e.1 += ms;
            e.3 += cycles;
        } else if self.used < MAX {
            self.cur[self.used] = (name, ms, part, cycles);
            self.used += 1;
        }
    }

    fn close(&mut self) {
        if let Some((name, t, c)) = self.open.take() {
            self.add(name, t.elapsed().as_secs_f32() * 1e3, false, wts_trace::threads::cycles().0.saturating_sub(c));
        }
    }
}

/// Starts a step of the frame on the frame thread and ends the step before it.
pub fn section(name: &'static str) {
    wts_trace::threads::section(name);
    STATE.with_borrow_mut(|s| {
        s.close();
        s.open = Some((name, Instant::now(), wts_trace::threads::cycles().0));
    });
}

/// A suspect inside a step, timed until dropped. Made by [`part!`](crate::part).
pub struct Part(&'static str, Instant, u64);

impl Part {
    pub fn new(name: &'static str) -> Part {
        Part(name, Instant::now(), wts_trace::threads::cycles().0)
    }
}

impl Drop for Part {
    fn drop(&mut self) {
        let ms = self.1.elapsed().as_secs_f32() * 1e3;
        let cycles = wts_trace::threads::cycles().0.saturating_sub(self.2);
        let _ = STATE.try_with(|s| s.borrow_mut().add(self.0, ms, true, cycles));
    }
}

/// Times the rest of the block as a named suspect: a trace zone and a line in the longest
/// frames' lists.
#[macro_export]
macro_rules! part {
    ($name:literal) => {
        wts_trace::zone!($name);
        let _spike_part = $crate::spikes::Part::new($name);
    };
}

/// The GPU's own time for the open frame (timestamp queries), for the long-frame list.
pub fn gpu(ms: f64) {
    STATE.with_borrow_mut(|s| s.gpu_ms = ms as f32);
}

/// Ends frame `n`, which began `at` seconds into the run and took `ms`. A frame that is not
/// `counted` (a picture was saved, a log line printed) is not kept among the longest, but is
/// kept in the long-frame list with a mark.
pub fn frame(n: u64, at: f64, ms: f32, counted: bool) {
    STATE.with_borrow_mut(|s| {
        s.close();
        let f = Frame { n, at, ms, gpu_ms: s.gpu_ms, counted, used: s.used, parts: s.cur };
        s.gpu_sum = (s.gpu_sum.0 + f64::from(s.gpu_ms), s.gpu_sum.1 + 1);
        if counted {
            for list in [Some(&mut s.all), (at >= 1.0).then_some(&mut s.late)].into_iter().flatten() {
                let least = (0..KEEP).min_by(|a, b| list[*a].ms.total_cmp(&list[*b].ms)).unwrap_or(0);
                if ms > list[least].ms {
                    list[least] = f;
                }
            }
        }
        if ms >= long_ms() {
            if s.long.len() < s.long.capacity() {
                s.long.push(f);
            } else {
                s.long_missed += 1;
            }
        }
        s.used = 0;
    });
}

/// What a long frame's largest step says about where the time went. `usual_gpu` is the run's
/// mean GPU time per frame: the GPU's clock keeps running while it serves other programs, so
/// a frame far above it was held up on the GPU, by other programs or by an unusually heavy frame.
fn verdict(name: &str, wall: f32, cpu: f32, frame_ms: f32, gpu_ms: f32, usual_gpu: f32) -> String {
    let step = name.trim_start_matches("play: ");
    if wall < 0.5 * frame_ms {
        return format!("spread over several steps (largest: {step})");
    }
    if cpu >= 0.7 * wall {
        return format!("our CPU work in {step}");
    }
    match step {
        "wait for the GPU" => format!("waiting on the GPU (its clock read {gpu_ms:.1} ms for passes that take {usual_gpu:.1} ms on average in this run)"),
        "present" => "blocked in the present call (Vulkan)".to_string(),
        "render" => "blocked inside a Vulkan call while recording or submitting the frame".to_string(),
        _ => format!("frame thread not running inside {step} (blocked or taken off the core)"),
    }
}

/// The longest frames of the run, and the longest after its first second.
pub fn print() {
    STATE.with_borrow(|s| {
        for (title, list) in [("longest frames", s.all), ("longest frames after the first second", s.late)] {
            let mut list = list;
            list.sort_by(|a, b| b.ms.total_cmp(&a.ms));
            println!("{title}:");
            for f in list.iter().filter(|f| f.ms > 0.0) {
                let mut line = format!("  frame {} at {:.2} s, {:.2} ms:", f.n, f.at, f.ms);
                for part in [false, true] {
                    let mut any = false;
                    for e in f.parts[..f.used].iter().filter(|e| e.2 == part && e.1 >= 0.3) {
                        line += &format!("{} {} {:.1}", if any { "," } else if part { "; inside:" } else { "" }, e.0.trim_start_matches("play: "), e.1);
                        any = true;
                    }
                }
                println!("{line}");
            }
        }
        let late = s.late.iter().map(|f| f.ms).fold(0.0f32, f32::max);
        println!("worst frame after the first second: {late:.2} ms");

        // Every long frame: wall and (CPU) milliseconds per step.
        let cycles_per_ms = s.began.map_or(0.0, |(t, tsc)| wts_trace::threads::cycles().1.wrapping_sub(tsc) as f64 / (t.elapsed().as_secs_f64() * 1e3).max(1e-9));
        let cpu_ms = |cycles: u64| if cycles_per_ms > 0.0 { (cycles as f64 / cycles_per_ms) as f32 } else { 0.0 };
        let usual_gpu = (s.gpu_sum.0 / s.gpu_sum.1.max(1) as f64) as f32;
        let counted = s.long.iter().filter(|f| f.counted).count();
        println!("frames over {:.0} ms: {} ({counted} counted in the frame times, {} with a picture or log line; {} more not kept); step wall ms (CPU ms of the frame thread):", long_ms(), s.long.len(), s.long.len() - counted, s.long_missed);
        for f in &s.long {
            let steps = || f.parts[..f.used].iter().filter(|e| !e.2);
            let top = steps().max_by(|a, b| a.1.total_cmp(&b.1)).copied().unwrap_or(("", 0.0, false, 0));
            let (wall, cpu): (f32, f32) = steps().fold((0.0, 0.0), |a, e| (a.0 + e.1, a.1 + cpu_ms(e.3)));
            let mut line = format!("  frame {} at {:.2} s, {:.1} ms{}, GPU {:.1} ms, frame thread CPU {:.1} ms, outside steps {:.1} ms: {}.", f.n, f.at, f.ms, if f.counted { "" } else { " (not counted)" }, f.gpu_ms, cpu, (f.ms - wall).max(0.0), verdict(top.0, top.1, cpu_ms(top.3), f.ms, f.gpu_ms, usual_gpu));
            for part in [false, true] {
                let mut any = false;
                for e in f.parts[..f.used].iter().filter(|e| e.2 == part && e.1 >= 1.0) {
                    line += &format!("{} {} {:.1} ({:.1})", if any { "," } else if part { "; inside:" } else { "" }, e.0.trim_start_matches("play: "), e.1, cpu_ms(e.3));
                    any = true;
                }
            }
            println!("{line}");
        }
    });
}

/// Before the first frame: what was timed during start-up is not the first frame's. Also
/// reserves the long-frame list, so no frame allocates.
pub fn start() {
    STATE.with_borrow_mut(|s| {
        (s.used, s.open) = (0, None);
        s.long.clear();
        s.long.reserve(LONG_KEEP);
        s.long_missed = 0;
        s.gpu_sum = (0.0, 0);
        s.began = Some((Instant::now(), wts_trace::threads::cycles().1));
        long_ms();
    });
}
