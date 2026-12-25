//! `wts-loadtrace`: reads the traces `WTS_LOAD_TRACE` writes, and the two
//! helpers the cold-cache runs need.
//!
//! ```text
//! wts-loadtrace report NAME trace.tsv [trace.tsv ..] [-- NAME trace.tsv ..]
//!     per case: the stage timeline (median of the runs, lowest and highest
//!     wall time) and the numbers behind the slice and the critical path
//! wts-loadtrace purge PATH [PATH ..]
//!     opens every file under the paths once with FILE_FLAG_NO_BUFFERING,
//!     which makes Windows drop the file's pages from the standby cache when
//!     no other handle or mapping holds them
//! wts-loadtrace probe FILE [SAMPLES]
//!     times cached-path 4 KB reads at random offsets: a few microseconds when
//!     the pages are in the OS cache, a disk access when they are not
//! ```

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

struct Ev {
    kind: char,
    name: String,
    thread: u32,
    t0: u64,
    t1: u64,
    cyc: u64,
    v: [u64; 4],
    text: String,
}

struct Trace {
    pre_main_ms: f64,
    hz: f64,
    ev: Vec<Ev>,
}

fn parse(path: &str) -> Trace {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut t = Trace { pre_main_ms: 0.0, hz: 1.0, ev: Vec::new() };
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        match f[0] {
            "#pre_main_s" => t.pre_main_ms = f[1].parse::<f64>().unwrap() * 1e3,
            "#tsc_hz" => t.hz = f[1].parse().unwrap(),
            "#events" => {}
            _ => {
                let n = |i: usize| f[i].parse::<u64>().unwrap_or(0);
                t.ev.push(Ev { kind: f[0].chars().next().unwrap(), name: f[1].into(), thread: n(2) as u32, t0: n(3), t1: n(4), cyc: n(5), v: [n(6), n(7), n(8), n(9)], text: f.get(10).unwrap_or(&"").to_string() });
            }
        }
    }
    t
}

#[derive(Clone, Copy)]
struct Row {
    wall: f64,
    cpu: f64,
    bytes: f64,
    count: f64,
    faults: f64,
}

const NA: f64 = f64::NAN;

/// Length of the union of intervals, ms.
fn union_ms(mut iv: Vec<(u64, u64)>) -> f64 {
    iv.sort();
    let (mut total, mut end) = (0u64, 0u64);
    for (a, b) in iv {
        if b > end {
            total += b - a.max(end);
            end = b;
        }
    }
    total as f64 / 1e6
}

struct Agg {
    wall: f64,
    cpu: f64,
    count: f64,
    v: [f64; 4],
}

fn analyze(t: &Trace) -> (Vec<(String, Row)>, Vec<(String, f64)>) {
    let ms = |c: u64| c as f64 / t.hz * 1e3;
    let mut rows: Vec<(String, Row)> = Vec::new();
    let mut nums: Vec<(String, f64)> = Vec::new();

    let samples: Vec<&Ev> = t.ev.iter().filter(|e| e.kind == 'H').collect();
    let sample_at = |time: u64| samples.iter().rev().find(|s| s.t1 <= time).or(samples.first()).copied();
    let faults_at = |time: u64| sample_at(time).map_or(NA, |s| if s.v[2] == u64::MAX { NA } else { s.v[2] as f64 });
    let sampler_cyc = |time: u64| sample_at(time).map_or(0, |s| s.v[3]);
    let marks: Vec<&Ev> = t.ev.iter().filter(|e| e.kind == 'M').collect();
    let mark = |name: &str| marks.iter().find(|m| m.name == name).map_or(0, |m| m.t0);
    let agg = |name: &str, from: u64, to: u64, pick: &dyn Fn(&Ev) -> bool| -> Agg {
        let sel: Vec<&Ev> = t.ev.iter().filter(|e| (e.kind == 'S' || e.kind == 'T') && e.name == name && e.t0 >= from && e.t1 <= to && pick(e)).collect();
        let mut v = [0.0; 4];
        for e in &sel {
            for i in 0..4 {
                v[i] += e.v[i] as f64;
            }
        }
        Agg { wall: union_ms(sel.iter().map(|e| (e.t0, e.t1)).collect()), cpu: sel.iter().map(|e| ms(e.cyc)).sum(), count: sel.len() as f64, v }
    };
    let all = |_: &Ev| true;
    let end = u64::MAX;

    let friendly: &[(&str, &str)] = &[
        ("main entered", "1 process start to main (image load, runtime start)"),
        ("tracy client started", "2 Tracy client start"),
        ("args parsed", "3 arguments, deadline thread"),
        ("route loaded", "4 route file"),
        ("game archives opened", "5 game archives: open, map, entry tables"),
        ("world defs loaded", "6 world defs parsed from the game archives"),
        ("jobs + io started", "7 job system and I/O threads"),
        ("sector builder opened", "8 cooked index open + sector builder (catalog and index)"),
        ("streamer + loader + store ready", "9 streamer, loader, second store open"),
        ("renderer ready", "10 renderer create, total"),
        ("first sector set requested", "11 data bus, free thread, camera hint"),
        ("all start sectors drawn", "12 first sector set requested to every start sector drawable, total"),
        ("first frame rendered", "13 first frame (record, GPU, wait)"),
        ("frame 30 rendered", "(after) frames 1 to 30"),
    ];
    let t_req = mark("first sector set requested");
    let t_drawn = mark("all start sectors drawn");
    let t_first = mark("first frame rendered");
    let mut prev: Option<&Ev> = None;
    for m in &marks {
        let label = friendly.iter().find(|f| f.0 == m.name).map_or(m.name.as_str(), |f| f.1).to_string();
        let cyc = |e: &Ev| ms(e.cyc.saturating_sub(sampler_cyc(e.t0)));
        let row = match prev {
            None => Row { wall: t.pre_main_ms + m.t0 as f64 / 1e6, cpu: cyc(m), bytes: m.v[1] as f64, count: m.v[0] as f64, faults: faults_at(m.t0) },
            Some(p) => Row { wall: (m.t0 - p.t0) as f64 / 1e6, cpu: cyc(m) - cyc(p), bytes: (m.v[1] - p.v[1]) as f64, count: (m.v[0] - p.v[0]) as f64, faults: faults_at(m.t0) - faults_at(p.t0) },
        };
        rows.push((label, row));
        let sub = |rows: &mut Vec<(String, Row)>, label: &str, a: Agg, bytes: f64| rows.push((format!("    {label}"), Row { wall: a.wall, cpu: a.cpu, bytes, count: a.count, faults: NA }));
        if m.name == "renderer ready" {
            for (name, label) in [("vk loader + instance", "Vulkan loader and instance"), ("vk pick device + features", "pick device, query features"), ("vk create device", "create device (no swapchain: the renderer draws offscreen)"), ("vk allocator + command pool", "allocator, command pool")] {
                sub(&mut rows, label, agg(name, 0, end, &all), NA);
            }
            let modules = agg("shader module", 0, end, &all);
            sub(&mut rows, "shader modules (SPIR-V bytes)", agg("shader module", 0, end, &all), modules.v[0]);
            sub(&mut rows, "pipelines, all (layouts, modules, pipelines)", agg("pipelines (all)", 0, end, &all), NA);
            for (i, e) in t.ev.iter().filter(|e| e.kind == 'S' && e.name == "pipeline").enumerate() {
                rows.push((format!("        pipeline {}: {}", i + 1, e.text), Row { wall: (e.t1 - e.t0) as f64 / 1e6, cpu: ms(e.cyc), bytes: NA, count: 1.0, faults: NA }));
            }
            sub(&mut rows, "render targets, samplers, small buffers", agg("render targets + buffers", 0, end, &all), NA);
            sub(&mut rows, "reserve scene arrays (GPU memory)", agg("reserve scene arrays", 0, end, &all), NA);
        }
        if m.name == "all start sectors drawn" {
            let (a, b) = (t_req, t_first);
            sub(&mut rows, "sector load jobs (open cache file, submit read)", agg("sector load job", a, b, &all), NA);
            let reads = agg("sector read", a, b, &all);
            let bytes = reads.v[0];
            sub(&mut rows, "reads: sector cache files, submit to follow-up job", reads, bytes);
            let dec = agg("sector decode", a, b, &all);
            let bytes = dec.v[0];
            sub(&mut rows, "sector decode (package from the file bytes)", dec, bytes);
            sub(&mut rows, "sector build, not cached (should be 0)", agg("sector build (not cached)", a, b, &all), NA);
            let prep = agg("prepare chunk", a, b, &all);
            let prep_cpu = prep.cpu;
            sub(&mut rows, "prepare chunk jobs, total", prep, NA);
            // zstd belongs to the mapped range read just before it on the same thread.
            let mut last: HashMap<u32, &str> = HashMap::new();
            let mut zstd: HashMap<&str, Vec<&Ev>> = HashMap::new();
            for e in &t.ev {
                if e.kind == 'T' {
                    last.insert(e.thread, e.name.as_str());
                } else if e.kind == 'S' && e.name == "zstd" {
                    zstd.entry(last.get(&e.thread).copied().unwrap_or("?")).or_default().push(e);
                }
            }
            // Grouped pack reads (`Store::read_many`); a trace from before them has none.
            let grouped = t.ev.iter().any(|e| e.kind == 'S' && e.name == "pack read");
            let mut children = 0.0;
            for (kind, store, decode) in [("model", "store mesh", "model decode"), ("texture", "store texture", "texture decode")] {
                let page = agg(store, a, b, &all);
                let z: Vec<&Ev> = zstd.get(store).map(|v| v.iter().copied().filter(|e| e.t0 >= a && e.t1 <= b).collect()).unwrap_or_default();
                let z_cpu: f64 = z.iter().map(|e| ms(e.cyc)).sum();
                let z_in: f64 = z.iter().map(|e| e.v[0] as f64).sum();
                let z_out: f64 = z.iter().map(|e| e.v[1] as f64).sum();
                let d = agg(decode, a, b, &all);
                children += d.cpu;
                let (page_cpu, page_bytes) = (page.cpu, page.v[2]);
                // With grouped reads the blobs are in the read buffer already: the decode scope holds no page-in.
                let in_decode = if grouped { 0.0 } else { page_cpu };
                if grouped {
                    let read = agg("pack read", a, b, &|e| e.text == kind);
                    children += read.cpu + page_cpu;
                    let bytes = read.v[2];
                    sub(&mut rows, &format!("    {kind}s: grouped pack reads (bytes read, gaps included)"), read, bytes);
                } else {
                    sub(&mut rows, &format!("    {kind}s: page-in of mapped pack ranges (stored bytes)"), page, page_bytes);
                }
                rows.push((format!("        {kind}s: zstd (stored bytes in)"), Row { wall: union_ms(z.iter().map(|e| (e.t0, e.t1)).collect()), cpu: z_cpu, bytes: z_in, count: z.len() as f64, faults: NA }));
                rows.push((format!("        {kind}s: copy out of the decode buffer (decoded bytes)"), Row { wall: NA, cpu: d.cpu - in_decode - z_cpu, bytes: z_out, count: d.count, faults: NA }));
            }
            for (recipe, label) in [(0u64, "generated meshes, baked (copy; stored bytes)"), (1, "generated meshes, curve recipes (bend; recipe bytes)")] {
                let g = agg("generated mesh", a, b, &|e| e.v[0] == recipe);
                children += g.cpu;
                let bytes = g.v[2];
                nums.push((format!("generated mesh vertices, {}", if recipe == 1 { "curve recipes" } else { "baked" }), g.v[1]));
                sub(&mut rows, &format!("    {label}"), g, bytes);
            }
            // One scope a name before the grouped reads, one a sector with them
            // (number 0: the names it resolved; its read and decode are inside it).
            let mut mat = agg("material info", a, b, &all);
            children += mat.cpu;
            let vfs = agg("vfs read", a, b, &all);
            let vfs_bytes = vfs.v[1];
            if grouped {
                mat.count = mat.v[0];
                let read = agg("pack read", a, b, &|e| e.text == "material");
                let bytes = read.v[2];
                sub(&mut rows, "    material info from the cooked cache (names resolved)", mat, NA);
                sub(&mut rows, "        materials: grouped pack reads (bytes read, gaps included)", read, bytes);
            } else {
                sub(&mut rows, "    material info (names resolved; .mat bytes stored in the game archives)", mat, vfs_bytes);
            }
            sub(&mut rows, "    game archive files read while the sectors load (stored bytes; 0 = cooked cache only)", vfs, vfs_bytes);
            rows.push(("        prepare remainder (instances, draws, lookups, waits)".into(), Row { wall: NA, cpu: prep_cpu - children, bytes: NA, count: NA, faults: NA }));
            let main: Vec<Agg> = ["add chunk", "place chunks (pump)", "upload: copy to staging", "gpu submit + wait"].iter().map(|n| agg(n, a, t_drawn, &all)).collect();
            let main_wall: f64 = main.iter().map(|m| m.wall).sum();
            let main_cpu: f64 = main.iter().map(|m| m.cpu).sum();
            // The four scopes do not overlap, so this row is the sum of the four under it
            // and equals "path: main-thread upload work" below.
            rows.push(("    main thread: upload work, total of the four rows below".into(), Row { wall: main_wall, cpu: main_cpu, bytes: NA, count: NA, faults: NA }));
            let (up, tex) = (main[2].v[0], main[2].v[1]);
            for (m, label) in main.into_iter().zip(["    main thread: add chunk", "    main thread: place chunks in the scene arrays", "    main thread: copy to staging (bytes uploaded)", "    main thread: GPU submit and wait"]) {
                let bytes = if label.contains("staging") { up } else { NA };
                sub(&mut rows, label, m, bytes);
            }
            rows.push(("        of which texture upload".into(), Row { wall: NA, cpu: NA, bytes: tex, count: NA, faults: NA }));
            rows.push(("    main thread: rest of the wait loop (streamer update, 1 ms sleeps)".into(), Row { wall: (t_drawn - t_req) as f64 / 1e6 - main_wall, cpu: NA, bytes: NA, count: NA, faults: NA }));
        }
        prev = Some(m);
    }
    let total = t.pre_main_ms + t_first as f64 / 1e6;
    rows.push(("TOTAL process start to first frame with every start sector drawn".into(), Row { wall: total, cpu: marks.iter().find(|m| m.name == "first frame rendered").map_or(NA, |m| ms(m.cyc.saturating_sub(sampler_cyc(m.t0)))), bytes: NA, count: NA, faults: faults_at(t_first) }));

    // ---- numbers
    let at = |time: u64| t.pre_main_ms + time as f64 / 1e6;
    let stats = |name: &str, i: usize| t.ev.iter().find(|e| e.name == name).map_or(NA, |e| e.v[i] as f64);
    nums.push(("start sectors (within the load radius)".into(), stats("start", 0)));
    let drawable: Vec<&Ev> = t.ev.iter().filter(|e| e.name == "chunk drawable").collect();
    let dist: HashMap<&str, u64> = drawable.iter().map(|e| (e.text.as_str(), e.v[0])).collect();
    let needed: HashSet<&str> = dist.iter().filter(|(_, d)| **d <= 4000).map(|(s, _)| *s).collect();
    nums.push(("sectors within the object distance (4000 m)".into(), needed.len() as f64));
    let when = |limit: u64| drawable.iter().filter(|e| e.v[0] <= limit).map(|e| e.t1).max().map_or(NA, at);
    nums.push(("ms from process start: camera's own sector drawable".into(), when(0)));
    nums.push(("ms from process start: sectors within 2000 m drawable".into(), when(2000)));
    nums.push(("ms from process start: sectors within 4000 m drawable".into(), when(4000)));
    nums.push(("ms from process start: every start sector drawable".into(), at(t_drawn)));
    let prepares: Vec<&Ev> = t.ev.iter().filter(|e| e.kind == 'S' && e.name == "prepare chunk").collect();
    let first_prep = prepares.iter().map(|e| e.t1).min().unwrap_or(0);
    let last_prep = prepares.iter().map(|e| e.t1).max().unwrap_or(0);
    nums.push(("ms from process start: first chunk prepared".into(), at(first_prep)));
    nums.push(("ms from process start: last chunk prepared".into(), at(last_prep)));

    // Reads through the I/O backend.
    let reads: Vec<&Ev> = t.ev.iter().filter(|e| e.kind == 'S' && e.name == "sector read" && e.t1 <= t_first).collect();
    let q: Vec<&Ev> = t.ev.iter().filter(|e| e.kind == 'Q' && e.t0 <= t_first).collect();
    if !reads.is_empty() {
        let bytes: u64 = reads.iter().map(|e| e.v[0]).sum();
        let (a, b) = (reads.iter().map(|e| e.t0).min().unwrap(), reads.iter().map(|e| e.t1).max().unwrap());
        let secs = (b - a) as f64 / 1e9;
        let mut lat: Vec<f64> = reads.iter().map(|e| (e.t1 - e.t0) as f64 / 1e6).collect();
        lat.sort_by(f64::total_cmp);
        nums.push(("backend reads before the first frame".into(), reads.len() as f64));
        nums.push(("backend reads: MiB".into(), bytes as f64 / 1048576.0));
        nums.push(("backend reads: first submit to last completion, ms".into(), secs * 1e3));
        nums.push(("backend reads: reads per second".into(), reads.len() as f64 / secs));
        nums.push(("backend reads: MiB per second".into(), bytes as f64 / 1048576.0 / secs));
        nums.push(("backend reads: highest queue depth".into(), q.iter().filter(|e| e.name == "submit").map(|e| e.v[0]).max().unwrap_or(0) as f64));
        nums.push(("backend reads: latency median, ms".into(), lat[lat.len() / 2]));
        nums.push(("backend reads: latency max, ms".into(), *lat.last().unwrap()));
    }
    // Mapped ranges.
    let touched: Vec<&Ev> = t.ev.iter().filter(|e| e.kind == 'T' && e.t1 <= t_first).collect();
    let page_ms: f64 = touched.iter().map(|e| (e.t1 - e.t0) as f64 / 1e6).sum();
    let page_bytes: f64 = touched.iter().map(|e| e.v[2] as f64).sum();
    nums.push(("mapped pack ranges touched".into(), touched.len() as f64));
    nums.push(("mapped pack ranges: MiB".into(), page_bytes / 1048576.0));
    nums.push(("mapped pack ranges: page-in ms, summed over threads".into(), page_ms));
    nums.push(("mapped pack ranges: 4 KB pages per second of page-in time".into(), page_bytes / 4096.0 / (page_ms / 1e3)));
    nums.push(("mapped pack ranges: wall ms with at least one page-in running".into(), union_ms(touched.iter().map(|e| (e.t0, e.t1)).collect())));
    nums.push(("hard page faults, process start to first frame".into(), faults_at(t_first)));
    nums.push(("hard page faults during the streaming stage".into(), faults_at(t_drawn) - faults_at(t_req)));

    // Read requests while the sectors load, by where they go. A page-in of a
    // mapped range is not a request: the OS reads it fault by fault.
    let window = |e: &&Ev| e.kind == 'S' && e.t0 >= t_req && e.t1 <= t_first;
    let pack: Vec<&Ev> = t.ev.iter().filter(window).filter(|e| e.name == "pack read").collect();
    let archive: Vec<&Ev> = t.ev.iter().filter(window).filter(|e| e.name == "vfs read").collect();
    let archive_files: HashSet<(&str, u64)> = archive.iter().map(|e| (e.text.as_str(), e.v[0])).collect();
    let in_window = touched.iter().filter(|e| e.t0 >= t_req).count();
    nums.push(("requests while the sectors load: sector cache files".into(), reads.iter().filter(|e| e.t0 >= t_req).count() as f64));
    nums.push(("requests while the sectors load: game archive file reads (0 = cooked cache only)".into(), archive.len() as f64));
    nums.push(("requests while the sectors load: distinct game archive files".into(), archive_files.len() as f64));
    nums.push(("requests while the sectors load: game archive MiB (stored)".into(), archive.iter().map(|e| e.v[1] as f64).sum::<f64>() / 1048576.0));
    nums.push(("requests while the sectors load: grouped pack reads".into(), pack.len() as f64));
    nums.push(("requests while the sectors load: grouped pack reads, MiB (gaps included)".into(), pack.iter().map(|e| e.v[2] as f64).sum::<f64>() / 1048576.0));
    for kind in ["material", "model", "texture"] {
        let of: Vec<&&Ev> = pack.iter().filter(|e| e.text == kind).collect();
        nums.push((format!("grouped pack reads, {kind}s: reads"), of.len() as f64));
        nums.push((format!("grouped pack reads, {kind}s: blobs"), of.iter().map(|e| e.v[3] as f64).sum()));
        nums.push((format!("grouped pack reads, {kind}s: MiB (gaps included)"), of.iter().map(|e| e.v[2] as f64).sum::<f64>() / 1048576.0));
    }
    nums.push(("requests while the sectors load: all explicit reads (sector files + archive files + pack reads)".into(), (reads.iter().filter(|e| e.t0 >= t_req).count() + archive.len() + pack.len()) as f64));
    nums.push(("while the sectors load: pack blobs used (paged in from a mapping, or cut out of a grouped read)".into(), in_window as f64));
    nums.push(("materials: names resolved while the sectors load".into(), {
        let m: Vec<&Ev> = t.ev.iter().filter(window).filter(|e| e.name == "material info").collect();
        if pack.is_empty() { m.len() as f64 } else { m.iter().map(|e| e.v[0] as f64).sum() }
    }));

    // ---- the slice: what the sectors within the object distance used
    let sector_of = |e: &Ev| prepares.iter().find(|p| p.thread == e.thread && e.t0 >= p.t0 && e.t0 <= p.t1).map(|p| p.text.as_str());
    let mut users: HashMap<(&str, u64), HashSet<&str>> = HashMap::new();
    // (kind, key) -> ranges (file, offset, stored bytes)
    let mut ranges: HashMap<(&str, u64), Vec<(String, u64, u64)>> = HashMap::new();
    let mut last_key: HashMap<(u32, &str), u64> = HashMap::new();
    for e in t.ev.iter().filter(|e| e.t0 >= t_req && e.t0 <= t_first) {
        let kind = match (e.kind, e.name.as_str()) {
            ('U', "model use") | ('T', "store mesh") => "model",
            ('U', "texture use") | ('T', "store texture") => "texture",
            ('U', "material use") | ('S', "vfs read") | ('T', "store material") => "material",
            _ => continue,
        };
        if e.kind == 'U' {
            last_key.insert((e.thread, kind), e.v[0]);
            if let Some(s) = sector_of(e) {
                users.entry((kind, e.v[0])).or_default().insert(s);
            }
        } else if let Some(key) = (if e.kind == 'T' { u64::from_str_radix(&e.text, 16).ok() } else { None }).or_else(|| last_key.get(&(e.thread, kind)).copied()) {
            let range = if e.kind == 'T' { (format!("pack {}", e.v[0]), e.v[1], e.v[2]) } else { (e.text.clone(), e.v[0], e.v[1]) };
            ranges.entry((kind, key)).or_default().push(range);
        }
    }
    let mut seen: HashSet<(String, u64)> = HashSet::new();
    let mut slice: BTreeMap<&str, [f64; 4]> = BTreeMap::new();
    for ((kind, key), list) in &ranges {
        let need = users.get(&(*kind, *key)).is_some_and(|s| s.iter().any(|x| needed.contains(x)));
        for (file, offset, len) in list {
            if seen.insert((file.clone(), *offset)) {
                let s = slice.entry(kind).or_default();
                s[0] += *len as f64;
                s[1] += 1.0;
                if need {
                    s[2] += *len as f64;
                    s[3] += 1.0;
                }
            }
        }
    }
    let mut sector = [0.0; 4];
    for r in &reads {
        sector[0] += r.v[0] as f64;
        sector[1] += 1.0;
        if needed.contains(r.text.as_str()) {
            sector[2] += r.v[0] as f64;
            sector[3] += 1.0;
        }
    }
    slice.insert("sector cache files", sector);
    let (mut all_b, mut need_b) = (0.0, 0.0);
    for (kind, s) in &slice {
        nums.push((format!("slice, {kind}: ranges read"), s[1]));
        nums.push((format!("slice, {kind}: MiB read"), s[0] / 1048576.0));
        nums.push((format!("slice, {kind}: ranges the sectors within 4000 m use"), s[3]));
        nums.push((format!("slice, {kind}: MiB the sectors within 4000 m use"), s[2] / 1048576.0));
        all_b += s[0];
        need_b += s[2];
    }
    nums.push(("slice: MiB read for the start set (sector files + pack ranges + materials)".into(), all_b / 1048576.0));
    nums.push(("slice: MiB the sectors within 4000 m use".into(), need_b / 1048576.0));
    nums.push(("slice: wasted share of bytes, percent".into(), (1.0 - need_b / all_b) * 100.0));
    let defs = agg("vfs read", 0, t_req, &all);
    nums.push(("before streaming: game archive files read (defs)".into(), defs.count));
    nums.push(("before streaming: game archive MiB read (stored)".into(), defs.v[1] / 1048576.0));
    nums.push(("textures: MiB of mips on the GPU when every start sector is drawn".into(), stats("texture stats", 0) / 1048576.0));
    nums.push(("textures: MiB the same textures take with every mip (all decoded)".into(), stats("texture stats", 1) / 1048576.0));
    nums.push(("textures on the GPU".into(), stats("texture stats", 2)));
    nums.push(("scene arrays: MiB in use".into(), stats("gpu memory", 0) / 1048576.0));
    nums.push(("scene arrays: MiB reserved".into(), stats("gpu memory", 1) / 1048576.0));

    // ---- critical path
    let d = |a: &str, b: &str| (mark(b) - mark(a)) as f64 / 1e6;
    let pre = t.pre_main_ms + mark("route loaded") as f64 / 1e6;
    let world = d("route loaded", "streamer + loader + store ready");
    let render = d("streamer + loader + store ready", "renderer ready");
    let glue = d("renderer ready", "first sector set requested");
    let jobs = (last_prep - t_req) as f64 / 1e6;
    let first_chunk = (first_prep - t_req) as f64 / 1e6;
    let tail = (t_drawn - last_prep) as f64 / 1e6;
    let upload = ["add chunk", "place chunks (pump)", "upload: copy to staging", "gpu submit + wait"].iter().map(|n| agg(n, t_req, t_drawn, &all).wall).sum::<f64>();
    let frame = (t_first - t_drawn) as f64 / 1e6;
    let longest = prepares.iter().max_by_key(|e| e.t1 - e.t0);
    nums.push(("path: before anything can start (process start to route loaded), ms".into(), pre));
    nums.push(("path: world setup (archives, defs, jobs, builder, loader), ms".into(), world));
    nums.push(("path: renderer create, ms".into(), render));
    nums.push(("path: bus and glue, ms".into(), glue));
    nums.push(("path: sector jobs, request to last chunk prepared, ms".into(), jobs));
    nums.push(("path: request to first chunk prepared, ms".into(), first_chunk));
    nums.push(("path: last chunk prepared to every sector drawable, ms".into(), tail));
    nums.push(("path: main-thread upload work during streaming, ms".into(), upload));
    nums.push(("path: first frame, ms".into(), frame));
    nums.push(("path: longest prepare job, ms".into(), longest.map_or(NA, |e| (e.t1 - e.t0) as f64 / 1e6)));
    nums.push(("path: longest prepare job, CPU ms".into(), longest.map_or(NA, |e| ms(e.cyc))));
    // Renderer on its own thread beside world setup and the sector jobs;
    // uploads start once the renderer and the first chunk both exist.
    let upload_start = (pre + render).max(pre + world + first_chunk);
    let finish = (upload_start + upload).max(pre + world + jobs + tail);
    nums.push(("path: critical path with the renderer beside world setup and sector jobs, ms".into(), finish + frame));
    nums.push(("path: measured total, ms".into(), t.pre_main_ms + t_first as f64 / 1e6));
    // Taken run by run: the median of this is not the difference of the two medians above.
    nums.push(("path: saving of that critical path against the measured total, ms".into(), t.pre_main_ms + t_first as f64 / 1e6 - (finish + frame)));
    (rows, nums)
}

/// One line per start sector, nearest first.
fn sectors(t: &Trace) {
    let ms = |c: u64| c as f64 / t.hz * 1e3;
    let at = |time: u64| t.pre_main_ms + time as f64 / 1e6;
    let find = |name: &str, id: &str| t.ev.iter().find(|e| e.kind == 'S' && e.name == name && e.text == id);
    let mut list: Vec<&Ev> = t.ev.iter().filter(|e| e.name == "chunk drawable").collect();
    list.sort_by_key(|e| e.v[0]);
    println!("\n| sector | distance m | cache file MiB | read ms | prepare job ms | of it curve recipes, CPU ms | models decoded | textures decoded | prepared at ms | drawable at ms |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for d in list {
        let id = d.text.as_str();
        let (Some(read), Some(prep)) = (find("sector read", id), find("prepare chunk", id)) else { continue };
        let inside = |name: &str, pick: &dyn Fn(&Ev) -> bool| -> Vec<&Ev> { t.ev.iter().filter(|e| e.name == name && e.thread == prep.thread && e.t0 >= prep.t0 && e.t1 <= prep.t1 && pick(e)).collect() };
        let bend: f64 = inside("generated mesh", &|e| e.v[0] == 1).iter().map(|e| ms(e.cyc)).sum();
        println!(
            "| {id} | {} | {:.1} | {:.1} | {:.1} | {:.1} | {} | {} | {:.0} | {:.0} |",
            d.v[0],
            read.v[0] as f64 / 1048576.0,
            (read.t1 - read.t0) as f64 / 1e6,
            (prep.t1 - prep.t0) as f64 / 1e6,
            bend,
            inside("model decode", &|_| true).len(),
            inside("texture decode", &|_| true).len(),
            at(prep.t1),
            at(d.t1)
        );
    }
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    if v.is_empty() { NA } else { v[v.len() / 2] }
}

fn cell(v: f64, digits: usize) -> String {
    if v.is_nan() { String::new() } else { format!("{v:.digits$}") }
}

fn report(args: &[String]) {
    for case in args.split(|a| a == "--") {
        let Some((name, files)) = case.split_first() else { continue };
        let runs: Vec<(Vec<(String, Row)>, Vec<(String, f64)>)> = files.iter().map(|f| analyze(&parse(f))).collect();
        let first = parse(&files[0]);
        println!("\n### {name} ({} runs)\n", runs.len());
        println!("| stage | wall ms (median) | lowest to highest | CPU ms | MiB | count | hard faults |");
        println!("|---|---:|---:|---:|---:|---:|---:|");
        for (i, (label, _)) in runs[0].0.iter().enumerate() {
            let col = |f: &dyn Fn(&Row) -> f64| -> Vec<f64> { runs.iter().filter_map(|r| r.0.get(i).filter(|x| &x.0 == label).map(|x| f(&x.1))).collect() };
            let mut wall = col(&|r| r.wall);
            let spread = if wall.iter().any(|w| w.is_nan()) { String::new() } else { format!("{:.1} to {:.1}", wall.iter().cloned().fold(f64::INFINITY, f64::min), wall.iter().cloned().fold(0.0, f64::max)) };
            let indent = label.len() - label.trim_start().len();
            println!(
                "| {}{} | {} | {} | {} | {} | {} | {} |",
                "&nbsp;".repeat(indent),
                label.trim_start(),
                cell(median(&mut wall), 1),
                spread,
                cell(median(&mut col(&|r| r.cpu)), 1),
                cell(median(&mut col(&|r| r.bytes)) / 1048576.0, 2),
                cell(median(&mut col(&|r| r.count)), 0),
                cell(median(&mut col(&|r| r.faults)), 0),
            );
        }
        println!("\n| number | median | lowest | highest |\n|---|---:|---:|---:|");
        for (i, (label, _)) in runs[0].1.iter().enumerate() {
            let mut v: Vec<f64> = runs.iter().filter_map(|r| r.1.get(i).filter(|x| &x.0 == label).map(|x| x.1)).collect();
            let m = median(&mut v);
            println!("| {label} | {} | {} | {} |", cell(m, 1), cell(v[0], 1), cell(*v.last().unwrap(), 1));
        }
        sectors(&first);
    }
}

fn files_under(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_dir() {
        for e in std::fs::read_dir(path).into_iter().flatten().flatten() {
            files_under(&e.path(), out);
        }
    } else {
        out.push(path.to_path_buf());
    }
}

#[cfg(windows)]
fn open_unbuffered(path: &Path) -> std::io::Result<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    // FILE_FLAG_NO_BUFFERING
    std::fs::OpenOptions::new().read(true).custom_flags(0x2000_0000).open(path)
}

#[cfg(not(windows))]
fn open_unbuffered(path: &Path) -> std::io::Result<std::fs::File> {
    std::fs::File::open(path)
}

fn purge(args: &[String]) {
    let mut files = Vec::new();
    for a in args {
        files_under(Path::new(a), &mut files);
    }
    let (mut ok, mut failed, mut bytes) = (0, 0, 0u64);
    for f in &files {
        match open_unbuffered(f) {
            Ok(h) => {
                ok += 1;
                bytes += h.metadata().map_or(0, |m| m.len());
            }
            Err(e) => {
                failed += 1;
                eprintln!("{}: {e}", f.display());
            }
        }
    }
    println!("purge: opened {ok} files unbuffered ({:.0} MiB), {failed} could not be opened", bytes as f64 / 1048576.0);
}

#[cfg(windows)]
fn read_at(f: &std::fs::File, buf: &mut [u8], at: u64) -> std::io::Result<usize> {
    std::os::windows::fs::FileExt::seek_read(f, buf, at)
}

#[cfg(not(windows))]
fn read_at(f: &std::fs::File, buf: &mut [u8], at: u64) -> std::io::Result<usize> {
    std::os::unix::fs::FileExt::read_at(f, buf, at)
}

fn probe(args: &[String]) {
    let path = &args[0];
    let n: usize = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(256);
    let f = std::fs::File::open(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let pages = f.metadata().unwrap().len() / 4096;
    let mut seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64 | 1;
    let mut buf = [0u8; 4096];
    let mut us = Vec::with_capacity(n);
    for _ in 0..n {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let t = Instant::now();
        read_at(&f, &mut buf, (seed % pages.max(1)) * 4096).unwrap();
        us.push(t.elapsed().as_secs_f64() * 1e6);
    }
    let total: f64 = us.iter().sum();
    us.sort_by(f64::total_cmp);
    println!("probe {path}: {n} cached-path 4 KB reads at random offsets: median {:.1} us, p90 {:.1} us, max {:.1} us, {:.0} reads/s", us[n / 2], us[n * 9 / 10], us[n - 1], n as f64 / (total / 1e6));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("report") => report(&args[1..]),
        Some("purge") => purge(&args[1..]),
        Some("probe") => probe(&args[1..]),
        _ => eprintln!("usage: wts-loadtrace report NAME FILE.. [-- NAME FILE..] | purge PATH.. | probe FILE [SAMPLES]"),
    }
}
