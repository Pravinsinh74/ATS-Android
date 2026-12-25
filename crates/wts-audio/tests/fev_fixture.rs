//! Tests of the bank event reader and player on a bank built here, chunk by
//! chunk. No game bytes: every value below is made up for the test.

use std::sync::Arc;

use wts_audio::fev::{self, Bank, Guid, InstrumentKind};
use wts_audio::fev_play::EventInstance;
use wts_audio::mixer::Sound;

fn g(n: u8) -> Guid {
    Guid([n; 16])
}

/// Little-endian byte builder for chunk bodies.
#[derive(Default)]
struct W(Vec<u8>);

impl W {
    fn u16(mut self, v: u16) -> Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn u32(mut self, v: u32) -> Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn f32(mut self, v: f32) -> Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn guid(mut self, n: u8) -> Self {
        self.0.extend([n; 16]);
        self
    }
    fn zeros(mut self, n: usize) -> Self {
        self.0.extend(std::iter::repeat_n(0u8, n));
        self
    }
    fn raw(mut self, b: &[u8]) -> Self {
        self.0.extend(b);
        self
    }
    fn string(self, s: &str) -> Self {
        self.u16(s.len() as u16).raw(s.as_bytes())
    }
    /// Array of same-size elements: count * 2 + 1, then the element size unless empty.
    fn fixed(mut self, elems: &[Vec<u8>]) -> Self {
        self = self.u16(elems.len() as u16 * 2 + 1);
        if let Some(first) = elems.first() {
            self = self.u16(first.len() as u16);
        }
        for e in elems {
            self = self.raw(e);
        }
        self
    }
    /// Array whose elements each carry a size: count * 2, then (size, bytes) each.
    fn variable(mut self, elems: &[Vec<u8>]) -> Self {
        self = self.u16(elems.len() as u16 * 2);
        for e in elems {
            self = self.u16(e.len() as u16).raw(e);
        }
        self
    }
    fn guids(self, ns: &[u8]) -> Self {
        let v: Vec<Vec<u8>> = ns.iter().map(|n| vec![*n; 16]).collect();
        self.fixed(&v)
    }
}

fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = id.to_vec();
    v.extend((body.len() as u32).to_le_bytes());
    v.extend(body);
    if body.len() % 2 == 1 {
        v.push(0);
    }
    v
}

fn list(kind: &[u8; 4], children: &[Vec<u8>]) -> Vec<u8> {
    let mut body = kind.to_vec();
    for c in children {
        body.extend(c);
    }
    chunk(b"LIST", &body)
}

/// One range test on a parameter, as a condition block with its size in front.
fn when(parameter: u8, flags: u32, min: f32, max: f32) -> Vec<u8> {
    let t = W::default().u32(0x11).guid(parameter).u32(flags).f32(min).f32(max).0;
    W::default().u32(t.len() as u32).raw(&t).0
}

struct Inst {
    timeline: u8,
    volume_db: f32,
    loop_count: i32,
    autopitch: Option<(u8, f32, f32)>,
    track: u8,
    conditions: Vec<u8>,
}

fn inst(i: Inst) -> Vec<u8> {
    let (ap, root, at_min) = i.autopitch.unwrap_or((0, 1.0, 1.0));
    let route = W::default().guid(i.track).u32(2).u32(u32::MAX).0;
    let body = W::default()
        .guid(i.timeline)
        .f32(i.volume_db)
        .f32(0.0)
        .u32(i.loop_count as u32)
        .u32(u32::from(i.loop_count == -1))
        .u32(0)
        .f32(100.0)
        .guid(0)
        .guid(ap)
        .f32(root)
        .f32(0.0)
        .u32(0x7fff_ffff)
        .u16(route.len() as u16)
        .raw(&route)
        .u32(2)
        .u32(0)
        .u32(0)
        .f32(at_min)
        .raw(&i.conditions)
        .0;
    chunk(b"INST", &body)
}

const NO_TEST: [u8; 4] = [0; 4];

// GUID bytes used below.
const BANK: u8 = 1;
const EVENT: u8 = 2;
const TIMELINE: u8 = 3;
const TRACK: u8 = 7;
const SHEET: u8 = 6;
const RPM: u8 = 10;
const PLAY: u8 = 11;
const LOW: u8 = 20;
const HIGH: u8 = 21;
const START: u8 = 22;
const END: u8 = 23;
const REGION: u8 = 30;

/// A small engine-like event: a start one-shot on the timeline, a loop region
/// held by `play`, a command that ends the event, and two looping samples on
/// an `rpm` sheet that cross-fade between 1000 and 1500.
fn fixture() -> Vec<u8> {
    let param = |id: u8, name: &str, min: f32, max: f32, default: f32| chunk(b"PRMB", &W::default().guid(id).u32(0).u32(0).string(name).f32(min).f32(max).f32(default).zeros(6).0);
    let point = |x: u32, y: f32| W::default().u32(x).f32(y).f32(0.0).u32(0).0;
    let fx = |x: f32| x.to_bits();
    let mut c: Vec<Vec<u8>> = vec![
        chunk(b"FMT ", &W::default().u32(146).0),
        chunk(b"BNKI", &W::default().guid(BANK).zeros(16).0),
        param(RPM, "rpm", 500.0, 2500.0, 500.0),
        param(PLAY, "play", 0.0, 1.0, 1.0),
        chunk(
            b"EVTB",
            &W::default()
                .guid(EVENT)
                .zeros(16)
                .guid(TIMELINE)
                .guid(4)
                .guid(5)
                .u32(0x7fff_ffff)
                .u32(0)
                .zeros(5)
                .guids(&[SHEET])
                .zeros(16)
                .u32(96_000)
                .guids(&[TRACK])
                .fixed(&[])
                .fixed(&[])
                .f32(2.0)
                .f32(50.0)
                .0,
        ),
    ];
    let boxed = |inst: u8, start: u32, len: u32| W::default().guid(inst).u32(start).u32(len).0;
    c.push(list(
        b"TMLN",
        &[
            chunk(
                b"TLNB",
                &W::default()
                    .guid(TIMELINE)
                    .fixed(&[boxed(END, 96_000, 0)])
                    .fixed(&[boxed(START, 0, 4800)])
                    .variable(&[])
                    .variable(&[W::default().guid(REGION).u32(4800).u16(0).u32(4800).0])
                    .fixed(&[])
                    .0,
            ),
            chunk(b"TRNB", &W::default().guid(31).guid(REGION).u32(9600).u32(9600).raw(&when(PLAY, 0x5020, 0.5, 1.0)).zeros(8).0),
        ],
    ));
    c.push(chunk(b"PMLB", &W::default().guid(SHEET).guid(RPM).guids(&[LOW, HIGH]).fixed(&[]).u32(0).0));
    c.push(chunk(b"CTRO", &W::default().guids(&[40, 41]).0));
    c.push(chunk(b"WAIB", &W::default().guid(LOW).guid(50).0));
    c.push(inst(Inst { timeline: 0, volume_db: 0.0, loop_count: -1, autopitch: Some((RPM, 1000.0, 0.5)), track: TRACK, conditions: when(RPM, 0x5220, 500.0, 1500.0) }));
    c.push(chunk(b"WAIB", &W::default().guid(HIGH).guid(51).0));
    c.push(inst(Inst { timeline: 0, volume_db: 0.0, loop_count: -1, autopitch: Some((RPM, 2000.0, 0.25)), track: TRACK, conditions: when(RPM, 0x5020, 1000.0, 2500.0) }));
    c.push(chunk(b"WAIB", &W::default().guid(START).guid(52).0));
    c.push(inst(Inst { timeline: TIMELINE, volume_db: -6.0, loop_count: 0, autopitch: None, track: TRACK, conditions: NO_TEST.to_vec() }));
    c.push(chunk(b"CMDB", &W::default().guid(END).u32(0).guid(EVENT).u32(0).0));
    c.push(inst(Inst { timeline: TIMELINE, volume_db: 0.0, loop_count: 0, autopitch: None, track: TRACK, conditions: NO_TEST.to_vec() }));
    for (wave, sample) in [(50u8, 0u32), (51, 1), (52, 2)] {
        let block = W::default().u32(0).u32(sample).u32(0).0;
        c.push(chunk(b"WAV ", &W::default().guid(wave).u16(block.len() as u16).raw(&block).0));
    }
    c.push(chunk(b"CTRL", &W::default().guid(40).guid(LOW).guid(60).u32(4).0));
    c.push(chunk(b"CTRL", &W::default().guid(41).guid(HIGH).guid(61).u32(4).0));
    c.push(chunk(b"CURV", &W::default().guid(60).guid(LOW).fixed(&[point(fx(1000.0), 1.0), point(fx(1500.0), 0.0)]).0));
    c.push(chunk(b"CURV", &W::default().guid(61).guid(HIGH).fixed(&[point(fx(1000.0), 0.0), point(fx(1500.0), 1.0)]).0));
    // A chunk type the reader does not know, with an odd size to exercise padding.
    c.push(chunk(b"ZZZZ", &[1, 2, 3]));
    let mut body = b"FEV ".to_vec();
    for x in &c {
        body.extend(x);
    }
    chunk(b"RIFF", &body)
}

fn guids_text() -> String {
    format!("{} event:/test/engine\n{} bank:/test\n", g(EVENT), g(BANK))
}

fn tone() -> Arc<Sound> {
    Arc::new(Sound::new(48_000, 1, (0..4800).map(|i| (i as f32 * 0.05).sin()).collect()))
}

fn instance(bank: &Bank) -> EventInstance {
    let e = bank.event_by_path("event:/test/engine").expect("the event is named");
    EventInstance::new(bank, e, &mut |_| Some(tone())).expect("the event lays out")
}

#[test]
fn walks_the_chunk_tree() {
    let b = fixture();
    let c = fev::chunks(&b).unwrap();
    assert_eq!(c.iter().filter(|c| c.list).count(), 1);
    assert_eq!(c.iter().filter(|c| &c.id == b"INST").count(), 4);
    let tlnb = c.iter().find(|c| &c.id == b"TLNB").unwrap();
    assert_eq!(tlnb.depth, 1);
    assert_eq!(c.last().unwrap().name(), "ZZZZ");
    assert_eq!(c.last().unwrap().data.len(), 3);
}

#[test]
fn reads_event_parameters_instruments_and_curves() {
    let mut bank = Bank::parse(&fixture()).unwrap();
    assert!(bank.problems.is_empty(), "{:?}", bank.problems);
    bank.apply_guids(&guids_text());
    assert_eq!(bank.version, 146);
    assert_eq!(bank.guid, g(BANK));
    let e = bank.event_by_path("event:/test/engine").unwrap().clone();
    assert_eq!((e.guid, e.timeline, e.min_distance, e.max_distance), (g(EVENT), g(TIMELINE), 2.0, 50.0));
    assert_eq!(e.layouts, vec![g(SHEET)]);
    assert_eq!(e.tracks, vec![g(TRACK)]);

    let rpm = &bank.parameters[&g(RPM)];
    assert_eq!((rpm.name.as_str(), rpm.min, rpm.max, rpm.default), ("rpm", 500.0, 2500.0, 500.0));

    let tl = &bank.timelines[&g(TIMELINE)];
    assert_eq!(tl.boxes.len(), 2);
    assert_eq!((tl.regions[0].start, tl.regions[0].length), (4800, 4800));
    assert_eq!(tl.transitions.len(), 1);
    assert_eq!(tl.transitions[0].conditions[0].parameter, g(PLAY));

    let sheet = &bank.layouts[&g(SHEET)];
    assert_eq!(sheet.parameter, g(RPM));
    assert_eq!(sheet.instruments, vec![g(LOW), g(HIGH)]);
    assert_eq!(sheet.controllers, vec![g(40), g(41)]);

    let low = &bank.instruments[&g(LOW)];
    assert!(matches!(low.kind, InstrumentKind::Wave { .. }));
    assert_eq!((low.body.loop_count, low.body.autopitch_parameter, low.body.autopitch_root, low.body.autopitch_at_min), (-1, g(RPM), 1000.0, 0.5));
    assert_eq!((low.body.conditions[0].min, low.body.conditions[0].max, low.body.conditions[0].flags), (500.0, 1500.0, 0x5220));
    assert_eq!(low.body.routing.output, g(TRACK));
    assert_eq!(bank.sample_of(&g(LOW)), Some(0));
    assert_eq!(bank.sample_of(&g(HIGH)), Some(1));
    assert_eq!(bank.sample_of(&g(START)), Some(2));
    assert!(matches!(bank.instruments[&g(END)].kind, InstrumentKind::Command { kind: 0, target } if target == g(EVENT)));

    let curve = &bank.curves[&g(60)];
    assert_eq!(curve.owner, g(LOW));
    assert_eq!(fev::eval_curve(curve, 1250.0, false), 0.5);
    assert_eq!(fev::eval_curve(curve, 400.0, false), 1.0);
    assert_eq!(fev::eval_curve(curve, 9000.0, false), 0.0);
    assert_eq!(bank.controllers[&g(41)].property, 4);
}

fn loops(inst: &EventInstance) -> Vec<(u32, f32, f32)> {
    let mut v: Vec<(u32, f32, f32)> = inst.sounding().filter(|s| s.sample < 2).map(|s| (s.sample, s.gain, s.pitch)).collect();
    v.sort_by_key(|s| s.0);
    v
}

#[test]
fn sheet_instruments_follow_the_parameter() {
    let mut bank = Bank::parse(&fixture()).unwrap();
    bank.apply_guids(&guids_text());
    let mut inst = instance(&bank);
    assert!(inst.set_parameter("rpm", 750.0));
    assert!(!inst.set_parameter("no_such", 1.0));
    inst.advance(0.01);
    assert_eq!(loops(&inst), vec![(0, 1.0, 0.75)]);

    // Inside the overlap both sound, and their fades add up to 1.
    inst.set_parameter("rpm", 1250.0);
    inst.advance(0.01);
    let both = loops(&inst);
    assert_eq!(both.len(), 2);
    assert!((both[0].1 - 0.5).abs() < 1e-6 && (both[1].1 - 0.5).abs() < 1e-6);
    assert!((both[0].2 - 1.25).abs() < 1e-6 && (both[1].2 - 0.625).abs() < 1e-6);

    // A range flagged 0x200 ends just below its upper bound.
    inst.set_parameter("rpm", 1500.0);
    inst.advance(0.01);
    assert_eq!(loops(&inst), vec![(1, 1.0, 0.75)]);

    // Values are held inside the parameter's range.
    inst.set_parameter("rpm", 99_999.0);
    inst.advance(0.01);
    assert_eq!(loops(&inst), vec![(1, 1.0, 0.25 + 0.75 * 2000.0 / 1500.0)]);

    // No step of the sweep leaves the event silent, and the summed fade never jumps.
    let mut last = None;
    for rpm in (500..=2500).step_by(5) {
        inst.set_parameter("rpm", rpm as f32);
        inst.advance(0.001);
        let sum: f32 = loops(&inst).iter().map(|s| s.1).sum();
        assert!(sum > 0.99 && sum < 1.01, "summed gain {sum} at {rpm}");
        if let Some(l) = last {
            assert!((sum - l as f32).abs() < 0.02);
        }
        last = Some(sum);
    }
}

#[test]
fn timeline_starts_loops_and_ends() {
    let mut bank = Bank::parse(&fixture()).unwrap();
    bank.apply_guids(&guids_text());
    let mut inst = instance(&bank);
    inst.advance(0.01);
    let start: Vec<_> = inst.sounding().filter(|s| s.sample == 2).collect();
    assert_eq!(start.len(), 1);
    assert!((start[0].gain - fev::db_to_gain(-6.0)).abs() < 1e-6);

    // While `play` is 1 the cursor returns from the region's end to its start.
    for _ in 0..500 {
        inst.advance(0.01);
        assert!(inst.cursor() < 9600.0, "cursor {} left the loop region", inst.cursor());
    }
    assert!(inst.cursor() >= 4800.0);
    assert!(!inst.finished());

    // With `play` at 0 it runs on to the command that ends the event.
    inst.set_parameter("play", 0.0);
    for _ in 0..250 {
        inst.advance(0.01);
    }
    assert!(inst.finished());
    assert_eq!(inst.sounding().count(), 0);
}

#[test]
fn coverage_counts_the_event() {
    let bank = Bank::parse(&fixture()).unwrap();
    let c = bank.coverage();
    assert_eq!(c.events, 1);
    assert_eq!(c.full + c.partly + c.none, 1);
    assert_eq!(c.none, 0);
}

#[test]
fn guid_text_round_trips() {
    let text = "{704a0df9-5d32-4ef5-8a01-0203040506ff}";
    let id = Guid::parse(text).unwrap();
    assert_eq!(id.0[..4], [0xf9, 0x0d, 0x4a, 0x70]);
    assert_eq!(id.to_string(), text);
    assert!(Guid::parse("not a guid").is_none());
    assert!(Guid::parse("{704a0df9}").is_none());
}

#[test]
fn rejects_what_is_not_a_bank() {
    assert!(Bank::parse(&[]).is_err());
    assert!(Bank::parse(b"RIFF").is_err());
    assert!(Bank::parse(b"RIFF\x04\0\0\0WAVE").is_err());
    assert!(Bank::parse(b"RIFF\xff\xff\xff\xffFEV ").is_err());
    // A chunk that claims more bytes than its parent holds.
    let mut b = fixture();
    b[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(Bank::parse(&b).is_err());
    // Lists nested past the depth cap.
    let mut deep = chunk(b"FMT ", &[146, 0, 0, 0]);
    for _ in 0..40 {
        deep = list(b"DEEP", &[deep]);
    }
    let mut body = b"FEV ".to_vec();
    body.extend(deep);
    assert!(Bank::parse(&chunk(b"RIFF", &body)).is_err());
}

/// Parses `b` and, when it parses, lays out and runs every event. The point is that nothing panics.
fn exercise(b: &[u8]) {
    let Ok(bank) = Bank::parse(b) else { return };
    let _ = bank.coverage();
    let _ = bank.describe(&[]);
    for e in &bank.events {
        let _ = bank.event_gaps(e);
        let Ok(mut inst) = EventInstance::new(&bank, e, &mut |_| Some(tone())) else { continue };
        let names: Vec<String> = inst.parameters().map(|p| p.0.to_string()).collect();
        for step in 0..40 {
            for n in &names {
                inst.set_parameter(n, step as f32 * 77.0);
            }
            inst.advance(0.05);
            let _ = inst.sounding().count();
        }
    }
}

#[test]
fn truncated_banks_never_panic() {
    let b = fixture();
    for n in 0..b.len() {
        exercise(&b[..n]);
        // The same cut with the RIFF size corrected, so the walk goes deeper.
        if n >= 12 {
            let mut c = b[..n].to_vec();
            c[4..8].copy_from_slice(&((n - 8) as u32).to_le_bytes());
            exercise(&c);
        }
    }
}

#[test]
fn bit_flipped_banks_never_panic() {
    let b = fixture();
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for round in 0..40_000 {
        let mut c = b.clone();
        for _ in 0..=(round % 4) {
            let at = (next() % c.len() as u64) as usize;
            if round % 7 == 0 {
                c[at] = next() as u8;
            } else {
                c[at] ^= 1 << (next() % 8);
            }
        }
        exercise(&c);
    }
    // Every single-bit flip of every byte, once.
    for at in 0..b.len() {
        for bit in 0..8 {
            let mut c = b.clone();
            c[at] ^= 1 << bit;
            exercise(&c);
        }
    }
}
