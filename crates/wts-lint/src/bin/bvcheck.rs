//! `bvcheck`: land-self gate step. Fails when this branch's own commits bumped BUILDER_VERSION to a
//! value main has already reached (two branches bumping N to N+1 merge cleanly and ship stale caches).
//! Value before = at the parent of the branch's newest non-merge commit touching the line; after = at
//! that commit; main = main's tip. Works after main was merged (main..HEAD is then the branch's own work).

use std::process::{Command, ExitCode};

use wts_lint::{check_builder_version, parse_builder_version};

const FILE: &str = "crates/wts-world/src/sector.rs";

fn git(args: &[&str]) -> Result<String, String> {
    let out = Command::new("git").args(args).output().map_err(|e| format!("running git: {e}"))?;
    if !out.status.success() {
        return Err(format!("git {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn version_at(rev: &str) -> Result<u32, String> {
    let text = git(&["show", &format!("{rev}:{FILE}")])?;
    parse_builder_version(&text).ok_or_else(|| format!("no BUILDER_VERSION in {rev}:{FILE}"))
}

fn run() -> Result<Option<String>, String> {
    let newest = git(&["log", "main..HEAD", "--no-merges", "-n", "1", "--format=%H", "-G", "BUILDER_VERSION: u32", "--", FILE])?;
    let newest = newest.trim();
    if newest.is_empty() {
        return Ok(None);
    }
    let base = version_at(&format!("{newest}^"))?;
    let branch = version_at(newest)?;
    let main = version_at("main")?;
    Ok(check_builder_version(base, branch, main))
}

fn main() -> ExitCode {
    match run() {
        Ok(None) => ExitCode::SUCCESS,
        Ok(Some(msg)) => {
            println!("{msg}");
            ExitCode::from(1)
        }
        Err(e) => {
            eprintln!("bvcheck: {e}");
            ExitCode::from(2)
        }
    }
}
