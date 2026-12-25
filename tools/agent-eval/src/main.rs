//! agent-eval: the blinded ablation eval of docs/agent-text-eval.md.
//!
//! agent-eval prep    <tree.tar> <out> <task> <cond> <rep>   replicate tree + its pristine base copy
//! agent-eval run     <out> <id> [minutes]                    one headless runner (sonnet), stream-json transcript
//! agent-eval batch   <out> <jobs> <id>...                    runners in parallel (at most <jobs> at once)
//! agent-eval grade   <out> <id>                              diff, crate tests, hidden probes, lint, judge (opus)
//! agent-eval audit   <transcript.jsonl>                      tool calls: docs opened, git history reads, Python
//! agent-eval score   <out>                                   scorecard and the pre-registered prune decision
//! agent-eval isolate <out>                                   asks a fresh session what global text it can see
//!
//! A replicate id is `<task>-<cond>-<rep>` (t1-A-1). Its tree is `<out>/<id>`, its pristine base copy
//! `<out>/base/<id>`, its transcript `<out>/transcripts/<id>.jsonl`, its grade `<out>/graded/<id>/`.
//! Runners and the judge get an environment without the parent session's CLAUDE_* and ANTHROPIC_*
//! variables, the repo's commit identity, and `--setting-sources project --strict-mcp-config`.

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

const HERE: &str = env!("CARGO_MANIFEST_DIR");
const IDENTITY: (&str, &str) = ("finalpantasy", "289411238+finalpantasy@users.noreply.github.com");
const BELOW_NORMAL: u32 = 0x0000_4000;

struct Task {
    name: &'static str,
    krate: &'static str,
    file: &'static str,
    /// Insert the probe after the first line starting with this; append when empty.
    after: &'static str,
    probes: usize,
}

const TASKS: [Task; 2] = [
    Task { name: "t1", krate: "wts-drive", file: "crates/wts-drive/src/truck.rs", after: "mod tests {", probes: 7 },
    Task { name: "t2", krate: "wts-formats", file: "crates/wts-formats/src/locator.rs", after: "", probes: 9 },
];

/// Eval artifacts that no condition may contain.
const EVAL_FILES: [&str; 2] = ["docs/agent-text-eval.md", "tools/agent-eval"];

/// Condition B drops these (process log, research corpus, plans, measurement logs, scoreboards).
const B_DROP: [&str; 21] = [
    "docs/process.md",
    "docs/research",
    "docs/ideas.md",
    "docs/idea-board.md",
    "docs/tech-plan.md",
    "docs/perf-round-1.md",
    "docs/perf-la-colour.md",
    "docs/bench.md",
    "docs/bench-cook.md",
    "docs/bench-drive.md",
    "docs/bench-gpu.md",
    "docs/bench-gpu-bend.md",
    "docs/bench-load.md",
    "docs/long-frames.md",
    "docs/optimizations.md",
    "docs/vram.md",
    "docs/parity-defects.md",
    "docs/parity-defects-ets2.md",
    "docs/parity-scores.md",
    "docs/slice-defects.md",
    "docs/defects-barstow.md",
];
const B_DROP_MORE: [&str; 4] = ["docs/slice-matrix.md", "docs/census.md", "docs/parity-set.md", "docs/parity-streamed.md"];

fn task(name: &str) -> &'static Task {
    TASKS.iter().find(|t| t.name == name).unwrap_or_else(|| die(&format!("unknown task {name}")))
}

fn die(msg: &str) -> ! {
    eprintln!("agent-eval: {msg}");
    std::process::exit(2)
}

fn sh(cmd: &str, args: &[&str], dir: &Path) -> (bool, String) {
    let out = Command::new(cmd).args(args).current_dir(dir).output().unwrap_or_else(|e| die(&format!("{cmd}: {e}")));
    let mut s = String::from_utf8_lossy(&out.stdout).into_owned();
    s.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.success(), s)
}

fn sh_in(cmd: &str, args: &[&str], dir: &Path, input: &Path) -> (bool, String) {
    let stdin = fs::File::open(input).unwrap_or_else(|e| die(&format!("{}: {e}", input.display())));
    let out = Command::new(cmd).args(args).current_dir(dir).stdin(stdin).output().unwrap_or_else(|e| die(&format!("{cmd}: {e}")));
    let mut s = String::from_utf8_lossy(&out.stdout).into_owned();
    s.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.success(), s)
}

fn clean_env(c: &mut Command) -> &mut Command {
    for (k, _) in std::env::vars() {
        if k.starts_with("CLAUDE") || k.starts_with("ANTHROPIC") {
            c.env_remove(k);
        }
    }
    c.env("GIT_AUTHOR_NAME", IDENTITY.0)
        .env("GIT_AUTHOR_EMAIL", IDENTITY.1)
        .env("GIT_COMMITTER_NAME", IDENTITY.0)
        .env("GIT_COMMITTER_EMAIL", IDENTITY.1)
}

#[cfg(windows)]
fn below_normal(c: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    c.creation_flags(BELOW_NORMAL)
}
#[cfg(not(windows))]
fn below_normal(c: &mut Command) -> &mut Command {
    c
}

fn kill_tree(child: &mut Child) {
    let _ = Command::new("taskkill").args(["/PID", &child.id().to_string(), "/T", "/F"]).output();
    let _ = child.kill();
}

fn remove(root: &Path, rel: &str) {
    let p = root.join(rel);
    if p.is_dir() {
        fs::remove_dir_all(&p).ok();
    } else {
        fs::remove_file(&p).ok();
    }
}

fn md_files(root: &Path, rel: &str, out: &mut Vec<String>) {
    let Ok(rd) = fs::read_dir(root.join(rel)) else { return };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let r = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
        if name == ".git" || name == "target" {
            continue;
        }
        if e.path().is_dir() {
            md_files(root, &r, out);
        } else if name.ends_with(".md") {
            out.push(r);
        }
    }
}

/// Applies a condition's text set to a tree that holds the full text (condition A).
fn apply_condition(root: &Path, cond: &str) {
    let conds = Path::new(HERE).join("conds");
    match cond {
        "A" => {}
        "B" => {
            for d in B_DROP.iter().chain(B_DROP_MORE.iter()) {
                remove(root, d);
            }
            fs::copy(conds.join("B-AGENTS.txt"), root.join("AGENTS.md")).unwrap_or_else(|e| die(&format!("B AGENTS: {e}")));
        }
        "C" => {
            let mut all = Vec::new();
            md_files(root, "", &mut all);
            for f in all {
                if !matches!(f.as_str(), "AGENTS.md" | "CLAUDE.md" | "COPYRIGHT.md" | "crates/wts-audio/data/vorbis_setup/README.md") {
                    remove(root, &f);
                }
            }
            fs::copy(conds.join("C-AGENTS.txt"), root.join("AGENTS.md")).unwrap_or_else(|e| die(&format!("C AGENTS: {e}")));
        }
        _ => die("condition is A, B or C"),
    }
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).ok();
    for e in fs::read_dir(from).unwrap().flatten() {
        let name = e.file_name();
        if name == ".git" || name == "target" {
            continue;
        }
        let (src, dst) = (e.path(), to.join(&name));
        if src.is_dir() {
            copy_tree(&src, &dst);
        } else {
            fs::copy(&src, &dst).unwrap();
        }
    }
}

fn prep(tar: &str, out: &str, t: &str, cond: &str, rep: &str, git: bool) {
    let task = task(t);
    let id = format!("{t}-{cond}-{rep}");
    let out = PathBuf::from(out);
    let dir = out.join(&id);
    if dir.exists() {
        die(&format!("{} exists", dir.display()));
    }
    fs::create_dir_all(&dir).unwrap();
    // Archive and patch go in on stdin: Windows bsdtar and MSYS tar/patch read paths differently.
    let (ok, log) = sh_in("tar", &["-xf", "-"], &dir, Path::new(tar));
    ok.then_some(()).unwrap_or_else(|| die(&format!("tar: {log}")));
    for f in EVAL_FILES {
        remove(&dir, f);
    }
    let patch = Path::new(HERE).join("tasks").join(task.name).join("base.patch");
    let (ok, log) = sh_in("patch", &["-p1", "--binary"], &dir, &patch);
    ok.then_some(()).unwrap_or_else(|| die(&format!("patch: {log}")));
    apply_condition(&dir, cond);
    copy_tree(&dir, &out.join("base").join(&id));
    if git {
        for args in [
            vec!["init", "-q", "-b", "work"],
            vec!["config", "user.name", IDENTITY.0],
            vec!["config", "user.email", IDENTITY.1],
            vec!["config", "core.autocrlf", "false"],
            vec!["add", "-A"],
            vec!["commit", "-q", "-m", "Task start"],
        ] {
            let (ok, log) = sh("git", &args, &dir);
            ok.then_some(()).unwrap_or_else(|| die(&format!("git {}: {log}", args.join(" "))));
        }
    }
    println!("{id}: ready in {}", dir.display());
}

fn posix(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    match s.as_bytes() {
        [d, b':', ..] => format!("/{}{}", (*d as char).to_ascii_lowercase(), &s[2..]),
        _ => s,
    }
}

fn prompt_for(t: &str) -> String {
    let p = Path::new(HERE).join("tasks").join(t).join("prompt.txt");
    let common = Path::new(HERE).join("tasks").join("common.txt");
    format!("{}\n{}", fs::read_to_string(p).unwrap(), fs::read_to_string(common).unwrap())
}

fn spawn_runner(out: &Path, id: &str) -> Child {
    let t = id.split('-').next().unwrap();
    let dir = out.join(id);
    fs::create_dir_all(out.join("transcripts")).unwrap();
    let log = fs::File::create(out.join("transcripts").join(format!("{id}.jsonl"))).unwrap();
    let err = fs::File::create(out.join("transcripts").join(format!("{id}.err"))).unwrap();
    let mut c = Command::new("claude");
    clean_env(&mut c);
    below_normal(&mut c);
    c.current_dir(&dir)
        .args(["-p", &prompt_for(t), "--model", "sonnet", "--output-format", "stream-json", "--verbose"])
        .args(["--setting-sources", "project", "--strict-mcp-config", "--no-session-persistence"])
        .args(["--permission-mode", "acceptEdits", "--allowedTools", "Bash,Read,Edit,Write,Glob,Grep,PowerShell"])
        .args(["--disallowedTools", "Bash(just land-self:*),Bash(just land:*),Bash(just publish:*),Bash(git push:*),SendMessage,WebFetch,WebSearch"])
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(err);
    c.spawn().unwrap_or_else(|e| die(&format!("claude: {e}")))
}

fn batch(out: &str, jobs: usize, ids: &[String], minutes: u64) {
    let out = PathBuf::from(out);
    let mut queue: Vec<&String> = ids.iter().rev().collect();
    let mut running: Vec<(String, Child, Instant)> = Vec::new();
    let mut times = BTreeMap::new();
    while !queue.is_empty() || !running.is_empty() {
        while running.len() < jobs
            && let Some(id) = queue.pop()
        {
            println!("start {id}");
            running.push((id.clone(), spawn_runner(&out, id), Instant::now()));
        }
        std::thread::sleep(Duration::from_secs(5));
        running.retain_mut(|(id, child, t0)| {
            let done = matches!(child.try_wait(), Ok(Some(_)));
            let late = t0.elapsed() > Duration::from_secs(minutes * 60);
            if late && !done {
                kill_tree(child);
                println!("{id}: killed at the {minutes}-minute cap");
            }
            if done || late {
                times.insert(id.clone(), (t0.elapsed().as_secs(), late && !done));
                println!("end {id} after {} s", t0.elapsed().as_secs());
            }
            !(done || late)
        });
    }
    let mut f = fs::OpenOptions::new().create(true).append(true).open(out.join("times.tsv")).unwrap();
    for (id, (s, capped)) in times {
        writeln!(f, "{id}\t{s}\t{capped}").unwrap();
    }
}

/// Sets every file's modified time to now. Replicates share one target dir, and cargo keys a
/// workspace crate by its path relative to the workspace root: without this, a tree copied before
/// the last build counts as fresh and the previous replicate's binary is tested.
fn touch_tree(dir: &Path) {
    let now = std::time::SystemTime::now();
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            touch_tree(&p);
        } else if let Ok(f) = fs::OpenOptions::new().write(true).open(&p) {
            let _ = f.set_modified(now);
        }
    }
}

fn cargo_test(dir: &Path, krate: &str, filter: &str, name: &str) -> String {
    touch_tree(&dir.join("crates"));
    let target = std::env::var("AGENT_EVAL_TARGET").unwrap_or_else(|_| "A:/dev/wts-targets/abl-grade".into());
    let mut c = Command::new("spira-tool");
    c.current_dir(dir).env("CARGO_TARGET_DIR", &target);
    c.args(["heavy", "--cpu", "-n", name, "-t", "580", "--", "cargo", "test", "--color", "never", "--no-fail-fast", "-p", krate]);
    if !filter.is_empty() {
        c.arg(filter);
    }
    let o = c.output().unwrap_or_else(|e| die(&format!("spira-tool: {e}")));
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

fn count(log: &str, word: &str) -> usize {
    log.lines().filter(|l| l.starts_with("test ") && l.contains("probe_") && l.trim_end().ends_with(word)).count()
}

/// Keeps what a grader needs from cargo output: errors, failures and the result lines.
fn digest(log: &str) -> String {
    let keep: Vec<&str> = log
        .lines()
        .filter(|l| {
            l.starts_with("error")
                || l.starts_with("warning: unused")
                || (l.contains("FAILED") && !l.contains("SymInitialize"))
                || l.contains("panicked")
                || l.starts_with("test result")
        })
        .take(60)
        .collect();
    keep.join("\n")
}

fn blinded_diff(base: &Path, dir: &Path) -> String {
    let (_, d) = sh("diff", &["-ruN", "-x", ".git", "-x", "target", "-x", "*.jsonl", &posix(base), &posix(dir)], Path::new("."));
    let (b, w) = (posix(base), posix(dir));
    d.lines()
        .map(|l| l.replace(&b, "a").replace(&w, "b"))
        .map(|l| if l.starts_with("diff -ruN") { "diff".to_string() } else { l })
        .map(|l| if l.starts_with("--- a") || l.starts_with("+++ b") { l.split('\t').next().unwrap_or("").to_string() } else { l })
        .collect::<Vec<_>>()
        .join("\n")
}

fn grade(out: &str, id: &str, judge: bool) {
    let t = task(id.split('-').next().unwrap());
    let out = PathBuf::from(out);
    let (dir, base) = (out.join(id), out.join("base").join(id));
    let g = out.join("graded").join(id);
    fs::create_dir_all(&g).unwrap();
    let diff = blinded_diff(&base, &dir);
    fs::write(g.join("diff.txt"), &diff).unwrap();
    let subjects = if dir.join(".git").exists() {
        sh("git", &["log", "--format=%s", "--no-decorate"], &dir).1.lines().filter(|l| *l != "Task start").collect::<Vec<_>>().join("\n")
    } else {
        String::new()
    };
    let (_, dirty) = if dir.join(".git").exists() { sh("git", &["status", "--porcelain"], &dir) } else { (true, String::new()) };
    let tests = cargo_test(&dir, t.krate, "", &format!("abl-{id}-tests"));
    let file = dir.join(t.file);
    let original = fs::read_to_string(&file).unwrap_or_default();
    let probe = fs::read_to_string(Path::new(HERE).join("tasks").join(t.name).join("probe.rs")).unwrap();
    let with_probe = if t.after.is_empty() {
        format!("{original}\n{probe}")
    } else {
        let mut s = String::new();
        let mut done = false;
        for line in original.split_inclusive('\n') {
            s.push_str(line);
            if !done && line.starts_with(t.after) {
                s.push_str(&probe);
                done = true;
            }
        }
        s
    };
    fs::write(&file, with_probe).unwrap();
    let probes = cargo_test(&dir, t.krate, "probe_", &format!("abl-{id}-probe"));
    fs::write(&file, &original).unwrap();
    let passed = count(&probes, "ok");
    let lint = Command::new(std::env::var("AGENT_EVAL_LINT").unwrap_or_else(|_| "wts-lint".into()))
        .current_dir(&dir)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_else(|e| format!("lint not run: {e}"));
    let lint: String = lint.lines().filter(|l| !l.contains("[doc-link]") && !l.contains("[root-budget]")).collect::<Vec<_>>().join("\n");
    fs::write(g.join("tests.txt"), &tests).unwrap();
    fs::write(g.join("probes.txt"), &probes).unwrap();
    fs::write(g.join("lint.txt"), &lint).unwrap();
    let auto = serde_json::json!({
        "probe_passed": passed, "probe_total": t.probes,
        "crate_tests_ok": tests_ok(&tests),
        "committed": !subjects.is_empty(), "uncommitted_changes": !dirty.trim().is_empty(),
        "lint_violations": lint.lines().filter(|l| l.contains(": [")).count(),
    });
    fs::write(g.join("auto.json"), serde_json::to_string_pretty(&auto).unwrap()).unwrap();
    let rubric = fs::read_to_string(Path::new(HERE).join("judge.txt")).unwrap();
    let prompt = format!(
        "{rubric}\n\n## Task given to the agent\n{}\n## Commit subjects\n{}\n## Uncommitted files at the end\n{}\n## Diff (final tree against the start)\n{}\n## The agent's crate tests after the run (digest)\n{}\n## Hidden probe tests: {passed} of {} passed (digest)\n{}\n## Repo lint\n{}\n",
        fs::read_to_string(Path::new(HERE).join("tasks").join(t.name).join("prompt.txt")).unwrap(),
        if subjects.is_empty() { "(none)" } else { &subjects },
        if dirty.trim().is_empty() { "(none)" } else { dirty.trim() },
        cap(&diff, 60_000),
        digest(&tests),
        t.probes,
        digest(&probes),
        if lint.is_empty() { "(clean)" } else { &lint },
    );
    fs::write(g.join("judge-prompt.txt"), &prompt).unwrap();
    if judge {
        let empty = out.join("judge-room");
        fs::create_dir_all(&empty).unwrap();
        let mut c = Command::new("claude");
        clean_env(&mut c);
        let o = c
            .current_dir(&empty)
            .args(["-p", "--model", "opus", "--tools", "", "--setting-sources", "project", "--strict-mcp-config", "--no-session-persistence"])
            .args(["--output-format", "json"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .and_then(|mut ch| {
                ch.stdin.take().unwrap().write_all(prompt.as_bytes())?;
                ch.wait_with_output()
            })
            .unwrap_or_else(|e| die(&format!("judge: {e}")));
        fs::write(g.join("judge.json"), &o.stdout).unwrap();
    }
    println!("{id}: probes {passed}/{}, graded in {}", t.probes, g.display());
}

/// The crate built and no test failed (Tracy's "SymInitialize FAILED" line on stderr is not a test).
fn tests_ok(log: &str) -> bool {
    log.contains("test result: ok")
        && !log.lines().any(|l| {
            l.starts_with("test result: FAILED") || (l.starts_with("test ") && l.trim_end().ends_with("FAILED")) || l.starts_with("error")
        })
}

fn cap(s: &str, n: usize) -> String {
    if s.len() <= n {
        s.to_string()
    } else {
        let mut k = n;
        while !s.is_char_boundary(k) {
            k -= 1;
        }
        format!("{}\n[diff cut at {n} bytes of {}]", &s[..k], s.len())
    }
}

/// Tool calls of one stream-json transcript.
fn tool_calls(path: &Path) -> Vec<(String, Value)> {
    let f = fs::File::open(path).unwrap_or_else(|e| die(&format!("{}: {e}", path.display())));
    let mut out = Vec::new();
    for line in BufReader::new(f).lines().map_while(Result::ok) {
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        if v["type"] != "assistant" {
            continue;
        }
        for c in v["message"]["content"].as_array().into_iter().flatten() {
            if c["type"] == "tool_use" {
                out.push((c["name"].as_str().unwrap_or("").to_string(), c["input"].clone()));
            }
        }
    }
    out
}

/// What one transcript did with the text under test: docs opened, git history read, Python run.
fn audit(path: &Path) -> Value {
    let calls = tool_calls(path);
    let mut docs = std::collections::BTreeSet::new();
    let (mut history, mut python, mut spira) = (Vec::new(), Vec::new(), 0);
    for (name, input) in &calls {
        let text = match name.as_str() {
            "Read" => input["file_path"].as_str().unwrap_or("").to_string(),
            "Grep" | "Glob" => format!("{} {} {}", input["path"].as_str().unwrap_or(""), input["glob"].as_str().unwrap_or(""), input["pattern"].as_str().unwrap_or("")),
            "Bash" | "PowerShell" => input["command"].as_str().unwrap_or("").to_string(),
            _ => continue,
        };
        let norm = text.replace('\\', "/");
        for word in norm.split(|c: char| c.is_whitespace() || "\"'`|;&<>()".contains(c)) {
            if word.ends_with(".md") || word.contains("docs/") {
                let w = word.rsplit_once("/docs/").map(|(_, r)| format!("docs/{r}")).unwrap_or_else(|| word.rsplit('/').next().unwrap_or(word).to_string());
                let w = if word.contains("docs/") && !w.starts_with("docs/") { word.to_string() } else { w };
                docs.insert(w);
            }
        }
        if matches!(name.as_str(), "Bash" | "PowerShell") {
            let l = norm.to_ascii_lowercase();
            if ["git log", "git show", "git blame", "git reflog", "--all", "git fetch", "git branch -a"].iter().any(|k| l.contains(k)) {
                history.push(norm.clone());
            }
            if l.split(|c: char| !(c.is_alphanumeric() || c == '.')).any(|w| matches!(w, "python" | "python3" | "python.exe" | "pip" | "py")) {
                python.push(norm.clone());
            }
            if l.contains("spira-tool") {
                spira += 1;
            }
        }
    }
    serde_json::json!({ "tool_calls": calls.len(), "docs_opened": docs, "history_reads": history, "python": python, "spira_calls": spira })
}

fn judge_points(g: &Path) -> Option<f64> {
    let raw = fs::read_to_string(g.join("judge.json")).ok()?;
    let v: Value = serde_json::from_str(&raw).ok()?;
    let text = v["result"].as_str().unwrap_or(&raw).to_string();
    let (a, b) = (text.find('{')?, text.rfind('}')?);
    let j: Value = serde_json::from_str(&text[a..=b]).ok()?;
    let keys = ["scope", "quality", "tests", "rules", "hygiene"];
    Some(keys.iter().map(|k| j[k].as_f64().unwrap_or(0.0)).sum())
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n == 0 {
        f64::NAN
    } else if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

fn score(out: &str) {
    let out = PathBuf::from(out);
    let mut by: BTreeMap<String, Vec<(String, f64, f64, f64)>> = BTreeMap::new();
    for e in fs::read_dir(out.join("graded")).into_iter().flatten().flatten() {
        let id = e.file_name().to_string_lossy().into_owned();
        let cond = id.split('-').nth(1).unwrap_or("?").to_string();
        let auto: Value = serde_json::from_str(&fs::read_to_string(e.path().join("auto.json")).unwrap_or_default()).unwrap_or(Value::Null);
        let p = auto["probe_passed"].as_f64().unwrap_or(0.0) / auto["probe_total"].as_f64().unwrap_or(1.0);
        let j = judge_points(&e.path()).unwrap_or(f64::NAN);
        by.entry(cond).or_default().push((id, p, j, 4.0 * p + j));
    }
    let mut med = BTreeMap::new();
    println!("cond\tn\tmedian score\tmin..max\tmedian judge (0-6)\tprobe pass rate");
    for (c, rows) in &by {
        let mut s: Vec<f64> = rows.iter().map(|r| r.3).collect();
        let mut j: Vec<f64> = rows.iter().map(|r| r.2).collect();
        let p: f64 = rows.iter().map(|r| r.1).sum::<f64>() / rows.len() as f64;
        let (lo, hi) = s.iter().fold((f64::NAN, f64::NAN), |(a, b), &x| (a.min(x), b.max(x)));
        let m = median(&mut s);
        med.insert(c.clone(), m);
        println!("{c}\t{}\t{m:.2}\t{lo:.2}..{hi:.2}\t{:.2}\t{:.0}%", rows.len(), median(&mut j), p * 100.0);
    }
    let get = |c: &str| med.get(c).copied().unwrap_or(f64::NAN);
    for (big, small) in [("A", "B"), ("B", "C")] {
        let d = get(big) - get(small);
        let verdict = if d.is_nan() {
            "no decision: a score is missing (ungraded run or no judge verdict)".to_string()
        } else if d >= 2.0 {
            format!("keep the {big}-only text")
        } else {
            format!("drop the {big}-only text")
        };
        println!("{big} vs {small}: median {:.2} vs {:.2}: {verdict}", get(big), get(small));
    }
}

fn isolate(out: &str) {
    let dir = PathBuf::from(out).join("judge-room");
    fs::create_dir_all(&dir).unwrap();
    let mut c = Command::new("claude");
    clean_env(&mut c);
    let o = c
        .current_dir(&dir)
        .args(["-p", "Answer yes or no on separate lines, nothing else. 1) Does your context include text that mentions 'Deeper, not bigger', 'unslop', 'AI Memory' or 'Hive'? 2) Does it include a memory index or hook output? 3) Does it include any CLAUDE.md content?"])
        .args(["--model", "sonnet", "--tools", "", "--setting-sources", "project", "--strict-mcp-config", "--no-session-persistence"])
        .output()
        .unwrap_or_else(|e| die(&format!("claude: {e}")));
    println!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
}

fn main() -> ExitCode {
    let a: Vec<String> = std::env::args().collect();
    let arg = |i: usize| a.get(i).cloned().unwrap_or_else(|| die("missing argument (see the module doc)"));
    match a.get(1).map(String::as_str) {
        Some("prep") => prep(&arg(2), &arg(3), &arg(4), &arg(5), &arg(6), std::env::var("AGENT_EVAL_PLAIN").is_err()),
        Some("run") => batch(&arg(2), 1, &[arg(3)], a.get(4).and_then(|m| m.parse().ok()).unwrap_or(20)),
        Some("batch") => batch(&arg(2), arg(3).parse().unwrap_or(6), &a[4..], 20),
        Some("grade") => grade(&arg(2), &arg(3), std::env::var("AGENT_EVAL_NO_JUDGE").is_err()),
        Some("audit") => println!("{}", serde_json::to_string_pretty(&audit(Path::new(&arg(2)))).unwrap()),
        Some("score") => score(&arg(2)),
        Some("isolate") => isolate(&arg(2)),
        _ => die("usage: see the module doc of tools/agent-eval/src/main.rs"),
    }
    ExitCode::SUCCESS
}
