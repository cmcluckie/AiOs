// SPDX-License-Identifier: GPL-2.0-only
//! The sweep (SPEC.tester.3, findings 0080): the breaker down a list of tests, one
//! break each, from one commit, and a tally written a line at a time as it goes, so
//! a sweep stopped partway goes on from where it stopped.  A break its own test
//! missed is not a hole until the whole suite has had it: another test may catch
//! it (findings 0078 item 8).  Every word in the tally is the program's.

use crate::brk::{self, Outcome};
use jigside::judge::{self, Jig};
use jigside::util::{absolute, plain, say, toml_error};
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Command;

/// The keys a sweep file may have beyond its list: the breaker's, given to each job.
const PASSED_ON: [&str; 10] = ["at", "prompt", "model", "num_ctx", "max_turns", "max_tokens", "think_tokens", "look_chars", "room_share", "max_lines"];

fn field(text: &str, key: &str) -> Option<String> {
    let t: toml::Table = toml::from_str(text).ok()?;
    t.get(key)?.as_str().map(String::from)
}

pub fn run(path: &str) -> i32 {
    let quiet = std::env::var_os("AGENT_QUIET").is_some();
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => {
            eprintln!("tester: {path} could not be read");
            return 2;
        }
    };
    let t: toml::Table = match toml::from_str(&text) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("tester: {}", toml_error(path, &text, &e));
            return 2;
        }
    };
    if let Some(k) = t.keys().find(|k| k.as_str() != "sweep" && k.as_str() != "tests" && !PASSED_ON.contains(&k.as_str())) {
        eprintln!("tester: {k} is not something a sweep has");
        return 2;
    }
    let name = t.get("sweep").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let at = t.get("at").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let tests: Vec<String> = t.get("tests").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.as_str()).map(String::from).collect();
    if name.is_empty() || !plain(&name, "._-") || tests.is_empty() || tests.iter().any(|x| x.is_empty() || !plain(x, "._-@") || x.contains("..")) {
        eprintln!("tester: a sweep is a name (sweep) and a list of tests (tests), as their files are named, letters, digits and . _ - @ only");
        return 2;
    }
    // each job is the sweep's own keys, as TOML, with the test's job, test and part
    let passed: String = PASSED_ON
        .iter()
        .filter_map(|k| t.get(*k).map(|v| format!("{k} = {v}\n")))
        .collect();
    let repo = absolute(&std::env::var("AGENT_REPO").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| ".".into()));
    let out = absolute(&std::env::var("AGENT_OUT").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "out/agent".into()));
    let dir = out.join(format!("sweep-{name}"));
    let breaks = dir.join("breaks");
    let tally = dir.join("tally.txt");
    if fs::create_dir_all(&breaks).is_err() {
        eprintln!("tester: {} could not be made", breaks.display());
        return 2;
    }
    let done: BTreeSet<String> = fs::read_to_string(&tally).unwrap_or_default().lines().filter_map(|l| l.split_whitespace().nth(1)).map(String::from).collect();
    let jig = Jig::from_env();
    let mut baseline: Option<String> = None;
    let mut wrote = 0;
    for test in &tests {
        if done.contains(test) {
            continue;
        }
        let stop = |why: &str| {
            eprintln!("tester: the sweep stops at {test}: {why}.  Nothing was written for it; run the sweep again to go on from here.");
            2
        };
        let Some(own) = Command::new("git").arg("-C").arg(&repo).arg("show").arg(format!("{at}:tests/{test}.toml")).output().ok().filter(|o| o.status.success()) else {
            return stop(&format!("there is no tests/{test}.toml at {at}"));
        };
        let own = String::from_utf8_lossy(&own.stdout).to_string();
        let code = field(&own, "code").unwrap_or_default();
        let isolates = field(&own, "isolates").unwrap_or_default();
        let line = if !isolates.starts_with("PART.") {
            format!("NOT-A-PART  {test}  isolates {}", if isolates.is_empty() { "nothing" } else { isolates.as_str() })
        } else {
            let job = format!("job = \"{name}-{test}\"\ntest = \"{test}\"\npart = \"{isolates}\"\ntry = 1\n{passed}");
            let j = match brk::parse_job(&job, &format!("the sweep's job for {test}")) {
                Ok(j) => j,
                Err(why) => return stop(&why),
            };
            match brk::run_job(&j).1 {
                Outcome::CannotRun(why) => return stop(&why),
                Outcome::NotGreen(l) => format!("NOT-GREEN   {test}  {l}"),
                Outcome::NoVerdict(why) => format!("NONE        {test}  no break was judged; {why}"),
                Outcome::Judged { how, line, dir: run } => {
                    let _ = fs::copy(run.join("break.diff"), breaks.join(format!("{test}.diff")));
                    if how == "caught" {
                        format!("CAUGHT      {test}  {line}")
                    } else {
                        // its own test missed it: the whole suite, without the break and with it
                        if baseline.is_none() {
                            say(quiet, &format!("running the whole suite at {at}, without a break, to know what is red already"));
                            match jig.run(&at, "", None) {
                                Ok(b) => baseline = Some(b),
                                Err(why) => return stop(&why),
                            }
                        }
                        say(quiet, &format!("{test} missed its break; running the whole suite with it in"));
                        let after = match jig.run(&at, "", Some(&run.join("fixed"))) {
                            Ok(a) => a,
                            Err(why) => return stop(&why),
                        };
                        let v = judge::verdict(baseline.as_deref().unwrap_or(""), &after, &code);
                        match v.newly_red.iter().find(|l| l.trim_start().starts_with("FAIL  ")) {
                            Some(l) => format!("ELSEWHERE   {test}  caught by {}: {}", judge::code_of(l), l.trim_start()),
                            None => format!("HOLE        {test}  no test went red with the break in; its own: {line}"),
                        }
                    }
                }
            }
        };
        if !append(&tally, &line) {
            eprintln!("tester: {} could not be written", tally.display());
            return 2;
        }
        wrote += 1;
        say(quiet, &line);
    }
    let all = fs::read_to_string(&tally).unwrap_or_default();
    let count = |w: &str| all.lines().filter(|l| l.starts_with(&format!("{w} "))).count();
    println!(
        "sweep {name} at {at}: {} tests in the tally, {wrote} new; {} caught, {} elsewhere, {} holes, {} none, {} not green, {} not a part; the tally is {}",
        all.lines().count(),
        count("CAUGHT"),
        count("ELSEWHERE"),
        count("HOLE"),
        count("NONE"),
        count("NOT-GREEN"),
        count("NOT-A-PART"),
        tally.display()
    );
    0
}

fn append(tally: &Path, line: &str) -> bool {
    let one = line.replace(['\n', '\r'], " ");
    fs::OpenOptions::new().create(true).append(true).open(tally).and_then(|mut f| writeln!(f, "{one}")).is_ok()
}
