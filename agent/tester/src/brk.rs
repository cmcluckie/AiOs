// SPDX-License-Identifier: GPL-2.0-only
//! A breaker: a builder pointed the other way (findings 0076, SPEC.agent.17).  It
//! is handed one part and one test of it that is green, and changes a line or two
//! of the part so the test should go red.  The program runs that one test on the
//! jig with the change and says what happened, from the test's own line: caught,
//! survived, or not a break.  The breaker never says a test is weak; it has no
//! tool to say it with, and what it writes as its reason is kept as its words.
//! The loop, the look and the limits are the builder's.  New for AiOs: nothing
//! here is ported.

use jigside::judge::{self, Jig};
use jigside::look;
use jigside::record::Runs;
use jigside::util::{absolute, now, plain, say, toml_error, toml_string};
use runtime::model::{Model, Stop};
use runtime::react::{self, Ended, Hooks, Step};
use runtime::{prompts, room};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

pub const MAX_FILES: usize = 8;

pub struct Job {
    job: String,
    test: String,
    part: String,
    at: String,
    try_: u64,
    prompt: String,
    model: String,
    num_ctx: u64,
    max_turns: u64,
    max_tokens: u64,
    think_tokens: u64,
    look_chars: u64,
    room_share: u64,
    max_lines: u64, // the most lines a break may change: "a line or two" (findings 0076 item 3)
    deadline: Option<u64>,
}

fn read_job(path: &str) -> Result<Job, String> {
    let text = fs::read_to_string(path).map_err(|_| format!("{path} could not be read"))?;
    parse_job(&text, path)
}

/// A breaker's job from its TOML, checked as a job file is; the sweep makes one per test.
pub fn parse_job(text: &str, path: &str) -> Result<Job, String> {
    let text = text.to_string();
    let t: toml::Table = toml::from_str(&text).map_err(|e| toml_error(path, &text, &e))?;
    let known = ["job", "test", "part", "at", "try", "prompt", "model", "num_ctx", "max_turns", "max_tokens", "think_tokens", "look_chars", "room_share", "max_lines", "deadline"];
    if let Some(k) = t.keys().find(|k| !known.contains(&k.as_str())) {
        return Err(format!("{k} is not something a breaker's job has"));
    }
    let s = |k: &str| -> Result<String, String> {
        match t.get(k) {
            Some(toml::Value::String(v)) => Ok(v.clone()),
            Some(_) => Err(format!("{k} is a string")),
            None => Err(format!("no {k}")),
        }
    };
    let n = |k: &str, d: Option<u64>, lo: u64, hi: u64| -> Result<u64, String> {
        let v = match t.get(k) {
            Some(toml::Value::Integer(v)) => *v,
            Some(_) => return Err(format!("{k} is a whole number")),
            None => return d.ok_or(format!("no {k}")),
        };
        if v < lo as i64 || v > hi as i64 {
            return Err(format!("{k} is {v}, outside {lo} to {hi}"));
        }
        Ok(v as u64)
    };
    let j = Job {
        job: s("job")?,
        test: s("test")?,
        part: s("part")?,
        at: s("at")?,
        try_: n("try", Some(1), 1, 1000)?,
        prompt: s("prompt")?,
        model: s("model")?,
        num_ctx: n("num_ctx", None, 2048, 1_048_576)?,
        max_turns: n("max_turns", Some(30), 1, 500)?,
        max_tokens: n("max_tokens", Some(12000), 256, 200_000)?,
        think_tokens: n("think_tokens", Some(8000), 0, 200_000)?,
        look_chars: n("look_chars", Some(8000), 500, 100_000)?,
        room_share: n("room_share", Some(60), 10, 90)?,
        max_lines: n("max_lines", Some(2), 1, 10)?,
        deadline: match t.get("deadline") {
            None => None,
            Some(toml::Value::Integer(v)) if *v > 0 => Some(*v as u64),
            Some(_) => return Err("deadline is a time in seconds since 1970".into()),
        },
    };
    let hex = j.at.len() >= 7 && j.at.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase());
    let part_ok = j.part.starts_with("PART.") && plain(&j.part, "._-@") && !j.part.contains("..");
    if !plain(&j.job, "._-@") || j.job.is_empty() || !plain(&j.test, "._-@") || j.test.is_empty() || !hex || !part_ok || !plain(&j.model, "._-:/") || !prompts::valid(&j.prompt) {
        return Err("job, test, part, at, model or prompt has a character a job may not".into());
    }
    Ok(j)
}

fn field(path: &Path, key: &str) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let t: toml::Table = toml::from_str(&text).ok()?;
    t.get(key)?.as_str().map(String::from)
}

const TOOLS: &str = r#"[{"type":"function","function":{"name":"look","description":"Look at your copy of the repo, as it stands with the test green. command is list (args: a folder), read (args: a file, then optionally the first and last line to show, or give them as start_line and end_line; at most 400 lines at a time; it answers with the file, the lines shown and how many it has, then each line with its number) or find (args: a word, then optionally a folder or file to look in; otherwise pool, specs, tests, index, findings and jig).","parameters":{"type":"object","properties":{"why":{"type":"string","description":"What you expect to learn from this look, in one sentence. A look without it is refused."},"command":{"type":"string","enum":["list","read","find"]},"args":{"type":"array","items":{"type":"string"}},"start_line":{"type":"integer"},"end_line":{"type":"integer"}},"required":["why","command","args"]}}},{"type":"function","function":{"name":"edit_file","description":"Change a file of the part on disk, in your copy: old, copied exactly from the file and there exactly once, is replaced by new. Nothing is run until you hand in with submit_break.","parameters":{"type":"object","properties":{"path":{"type":"string"},"old":{"type":"string","description":"The lines to replace, exactly as they are in the file, enough of them to be there once."},"new":{"type":"string"}},"required":["path","old","new"]}}},{"type":"function","function":{"name":"submit_break","description":"Hand in your break: what you changed on disk with edit_file, and any files given here, each its path and whole new content. Only existing files of the one part, a line or two changed in all. The program runs the one test on it and tells you what the test did. You do not say what that means.","parameters":{"type":"object","properties":{"why":{"type":"string","description":"What your change makes the part do wrong, in one sentence. A break without it is refused."},"files":{"type":"array","items":{"type":"object","properties":{"path":{"type":"string"},"content":{"type":"string"}},"required":["path","content"]}}},"required":["why"]}}}]"#;

struct Breaker<'a> {
    j: &'a Job,
    dir: PathBuf,
    base: PathBuf,        // the repo at the job's commit, never changed
    work: PathBuf,        // the breaker's copy, which its edits change
    home: String,         // the part's folder in the repo, with its slash: pool/PART.x@1/
    touched: Vec<String>, // files changed on disk since the last hand-in
    code: String,         // TST.x@1
    jig: &'a Jig,
    quiet: bool,
    budget: u64,
    est: room::Estimate,
    system: String,
    folded: usize,
    hand: u64,      // breaks run on the jig
    refused: u64,   // breaks refused before the jig
    no_builds: u64, // breaks whose copy did not build
    lines: u64,
    result: String,        // caught, survived or none
    said: String,          // the test's own line for the break that ended it
    breaker_said: String,  // the breaker's reason for that break: its words, never the verdict
    jig_down: Option<String>,
}

impl Breaker<'_> {
    /// an existing file of the one part, and nothing else
    fn may_change(&self, p: &str) -> Result<(), String> {
        let inside = p.starts_with(&self.home) && !p.contains("..") && !p.contains('\\') && !p.starts_with('/');
        if !inside || !self.base.join(p).is_file() {
            return Err(format!("only files of {} ({}), that are there already", self.j.part, self.home));
        }
        Ok(())
    }

    fn note_touched(&mut self, p: &str) {
        if !self.touched.iter().any(|t| t == p) {
            self.touched.push(p.to_string());
        }
    }

    /// the copy as the commit has it again: a refused or unbuilt break is not kept
    fn put_back(&mut self) {
        for p in std::mem::take(&mut self.touched) {
            let _ = fs::copy(self.base.join(&p), self.work.join(&p));
        }
    }

    fn edit(&mut self, args: &Value) -> String {
        let (Some(p), Some(old), Some(new)) = (args["path"].as_str(), args["old"].as_str(), args["new"].as_str()) else {
            return "edit_file needs path, old and new.  Nothing was changed.".into();
        };
        if let Err(why) = self.may_change(p) {
            return format!("refused: {why}.  Nothing was changed.");
        }
        let file = self.work.join(p);
        let text = fs::read_to_string(&file).unwrap_or_default();
        match text.matches(old).count() {
            0 => return format!("{p} does not hold old exactly as given.  Nothing was changed; look again and copy it exactly."),
            1 => {}
            n => return format!("{p} holds old {n} times; give more of the lines around it so it is there once.  Nothing was changed."),
        }
        if old.is_empty() || fs::write(&file, text.replacen(old, new, 1)).is_err() {
            return format!("{p} could not be changed.  Nothing was changed.");
        }
        self.note_touched(p);
        say(self.quiet, &format!("edit {p}"));
        format!("Edited {p} on disk.  Nothing is run until you hand it in with submit_break.")
    }

    /// what is on disk against the commit: the unified diff, and the lines changed
    /// (for each file, the more of the lines taken out and the lines put in)
    fn change(&self) -> (String, u64) {
        let (mut diff, mut lines) = (String::new(), 0u64);
        for p in &self.touched {
            let out = Command::new("diff").args(["-u", "--label", &format!("a/{p}"), "--label", &format!("b/{p}")]).arg(self.base.join(p)).arg(self.work.join(p)).output();
            let d = out.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            let count = |c: char, not: &str| d.lines().filter(|l| l.starts_with(c) && !l.starts_with(not)).count() as u64;
            lines += count('-', "---").max(count('+', "+++"));
            diff += &d;
        }
        (diff, lines)
    }

    /// One break handed in.  Some(how) when it ended the run.
    fn submit(&mut self, args: &Value) -> (String, Option<String>) {
        let why = args["why"].as_str().unwrap_or("").trim().to_string();
        // reason, then act, as a look does (decision 0092)
        if why.is_empty() {
            self.refused += 1;
            return ("refused: say why, in why: what your change makes the part do wrong, in one sentence.  Nothing was run.".into(), None);
        }
        let mut files = Vec::new();
        for f in args["files"].as_array().into_iter().flatten() {
            match (f["path"].as_str(), f["content"].as_str()) {
                (Some(p), Some(c)) if files.len() < MAX_FILES => files.push((p.to_string(), c.to_string())),
                _ => {
                    self.refused += 1;
                    return (format!("refused: each file is a path and its whole content, at most {MAX_FILES}.  Nothing was run."), None);
                }
            }
        }
        if let Some(why) = files.iter().find_map(|(p, _)| self.may_change(p).err()) {
            self.refused += 1;
            return (format!("refused: {why}.  The test, the spec and every other part are not yours to change.  Nothing was run."), None);
        }
        for (p, c) in &files {
            if fs::write(self.work.join(p), c).is_err() {
                self.refused += 1;
                self.put_back();
                return (format!("refused: {p} could not be written.  Your copy is as the commit has it again."), None);
            }
            self.note_touched(p);
        }
        let (diff, lines) = self.change();
        if lines == 0 {
            self.refused += 1;
            self.put_back();
            return ("refused: nothing changed: what you handed in is the part as it is.  Nothing was run.".into(), None);
        }
        if lines > self.j.max_lines {
            self.refused += 1;
            self.put_back();
            return (format!("refused: {lines} lines changed; a break is at most {}.  Your copy is as the commit has it again.  Nothing was run.", self.j.max_lines), None);
        }
        // the changed files alone, over the commit, on the jig; and that one test
        self.hand += 1;
        let h = self.hand;
        let fixed = self.dir.join("fixed");
        let _ = fs::remove_dir_all(&fixed);
        for p in &self.touched {
            let to = fixed.join(p);
            if let Some(parent) = to.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::copy(self.work.join(p), &to);
        }
        say(self.quiet, &format!("break {h}: {lines} line(s) of {}; running {} on the jig", self.touched.join(" "), self.j.test));
        let after = match self.jig.run(&self.j.at, &self.j.test, Some(&fixed)) {
            Ok(a) => a,
            Err(why) => {
                self.jig_down = Some(why.clone());
                return (format!("Break {h} was not run: {why}."), Some("error".into()));
            }
        };
        let _ = fs::write(self.dir.join("suite.txt"), &after);
        let own = judge::lines_of(&after, std::slice::from_ref(&self.code));
        let line = own.first().cloned().unwrap_or_default();
        let word = line.trim_start().split("  ").next().unwrap_or("").to_string();
        if word == "FAIL" && (line.contains("does not build") || (line.contains("build of ") && line.contains(" failed"))) {
            // red for the wrong reason: it proves nothing about the test (jig/mutate's NO-BUILD)
            self.no_builds += 1;
            self.put_back();
            say(self.quiet, &format!("break {h}: does not build"));
            let printed = judge::lift_verdict(&after, std::slice::from_ref(&self.code)).unwrap_or(line);
            return (format!("Break {h}: with your change the part does not build, so the test went red for the wrong reason.  That is not a break.  Your copy is as the commit has it again; make a change that still builds.  What was printed:\n{}", runtime::model::cut(&printed, 2000)), None);
        }
        let how = match word.as_str() {
            "FAIL" => "caught",
            "PASS" => "survived",
            _ => {
                self.jig_down = Some(format!("the jig printed no PASS or FAIL line for {}", self.code));
                return (format!("Break {h} was not judged: the test did not run."), Some("error".into()));
            }
        };
        self.result = how.into();
        self.said = line.clone();
        self.breaker_said = why;
        self.lines = lines;
        let _ = fs::write(self.dir.join("break.diff"), &diff);
        say(self.quiet, &format!("break {h}: {how}: {}", runtime::model::cut(&line, 140)));
        (format!("Break {h}: the test printed:\n{line}\nThat is the end of this job."), Some(how.into()))
    }
}

impl Hooks for Breaker<'_> {
    fn tools(&self) -> Vec<Value> {
        serde_json::from_str(TOOLS).expect("the breaker's tools are JSON")
    }

    fn before(&mut self, turn: u32, messages: &mut Vec<Value>, _tin: u64, _tout: u64) -> Result<(), (String, String)> {
        if let Some(d) = self.j.deadline {
            if now() >= d {
                return Err(("time".into(), format!("before call {turn}: the minutes are used")));
            }
        }
        let fixed = self.est.tokens(&self.system) + self.est.tokens(TOOLS);
        let dropped = room::drop_old_measured(messages, self.budget.saturating_sub(fixed), &self.est);
        if dropped > 0 {
            self.folded += dropped;
            say(self.quiet, &format!("call {turn}: {dropped} characters of old answers dropped to make room"));
        }
        Ok(())
    }

    fn call(&mut self, name: &str, args: &Value) -> Step {
        match name {
            "look" => {
                let why = args["why"].as_str().unwrap_or("").trim();
                if why.is_empty() {
                    return Step::Answer("refused: say why you are looking, in why: what you expect to learn from this look, in one sentence.  Nothing was looked at.".into());
                }
                let cmd = args["command"].as_str().unwrap_or("");
                let mut a: Vec<String> = args["args"].as_array().into_iter().flatten().filter_map(|v| v.as_str()).filter(|s| !s.is_empty()).take(6).map(String::from).collect();
                if let Some(s) = args["start_line"].as_u64() {
                    a.push(s.to_string());
                    if let Some(e) = args["end_line"].as_u64() {
                        a.push(e.to_string());
                    }
                }
                say(self.quiet, &format!("look {cmd} {}; why: {}", a.first().map(String::as_str).unwrap_or(""), runtime::model::cut(why, 120)));
                let (answer, _) = look::look(&self.work, cmd, &a);
                Step::Answer(room::cap(&answer, self.j.look_chars as usize))
            }
            "edit_file" => Step::Answer(self.edit(args)),
            "submit_break" => match self.submit(args) {
                (a, Some(how)) if how == "error" => Step::Finish(a.clone(), how, self.jig_down.clone().unwrap_or(a)),
                (a, Some(how)) => Step::Finish(a, how, String::new()),
                (a, None) => Step::Answer(a),
            },
            other => Step::Answer(format!("There is no tool {other}.  The tools are look, edit_file and submit_break.")),
        }
    }

    fn after(&mut self, turn: u32, left: u32) -> Option<String> {
        let mut n = format!("Call {turn} of {} done; {left} left.", self.j.max_turns);
        if left <= 5 {
            n += "  Five or fewer left: hand in a break with submit_break now.";
        }
        Some(n)
    }

    fn sent(&mut self, counted: u64, messages: &[Value]) {
        let plain = room::tokens(&self.system) + room::tokens(TOOLS) + room::size(messages);
        self.est.calibrate(counted, plain);
    }

    fn nudge(&mut self, stop: Stop, turn: u32, left: u32) -> String {
        let what = if stop == Stop::MaxTokens { "Your reply was cut off at its limit.  Keep the next reply shorter." } else { "You stopped without handing in a break." };
        format!("{what}  Call {turn} of {} done; {left} left.  Look further if you need to, then hand one in with submit_break.", self.j.max_turns)
    }
}

/// How one breaker's job ended, for the sweep: the program's words, never the model's.
pub enum Outcome {
    /// a break judged on the jig: "caught" or "survived", the test's own line, and
    /// the run's folder, which keeps break.diff and fixed/, the break's files
    Judged { how: String, line: String, dir: PathBuf },
    /// the breaker handed in no break that was judged
    NoVerdict(String),
    /// the test was not green on the jig, so there was nothing to break; its line
    NotGreen(String),
    /// the jig, the repo or the job could not be used: the sweep stops here
    CannotRun(String),
}

/// Runs the job; 0 a verdict (caught or survived), 1 none, 2 cannot run here.
pub fn run(jobpath: &str) -> i32 {
    match read_job(jobpath) {
        Ok(j) => run_job(&j).0,
        Err(why) => {
            eprintln!("tester: job {jobpath}: {why}");
            2
        }
    }
}

/// One breaker on one job: the exit code run gives, and how it ended.
pub fn run_job(j: &Job) -> (i32, Outcome) {
    let start = Instant::now();
    let quiet = std::env::var_os("AGENT_QUIET").is_some();
    let cannot = |why: String| {
        eprintln!("tester: {why}");
        (2, Outcome::CannotRun(why))
    };
    let repo = absolute(&std::env::var("AGENT_REPO").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| ".".into()));
    let out = absolute(&std::env::var("AGENT_OUT").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "out/agent".into()));
    let dir = out.join(format!("{}-try{}", j.job, j.try_));
    let base = dir.join("base");
    let (system, print) = match prompts::load(&repo.join("prompts"), &j.prompt) {
        Ok(p) => p,
        Err(why) => return cannot(why),
    };
    let recorded = format!("ollama:{}", j.model);
    let runs = Runs::new(&repo);
    let _ = fs::remove_dir_all(&dir);
    let work = dir.join("work");
    let _ = fs::create_dir_all(&base);
    let copied = Command::new("sh")
        .arg("-c")
        .arg("git -C \"$1\" archive \"$2\" | tar -xf - -C \"$3\" && rm -rf \"$3/runs\" \"$3/out\" && cp -a \"$3\" \"$4\"")
        .args(["copy", &repo.to_string_lossy(), &j.at, &base.to_string_lossy(), &work.to_string_lossy()])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !copied {
        return cannot(format!("could not copy the repo at {}", j.at));
    }
    let test_file = base.join(format!("tests/{}.toml", j.test));
    let (Some(code), Some(binds)) = (field(&test_file, "code"), field(&test_file, "binds")) else {
        return cannot(format!("no test {} at {}", j.test, j.at));
    };
    let Some(home) = ["pool", "lifted"].iter().map(|d| format!("{d}/{}/", j.part)).find(|d| base.join(d).is_dir()) else {
        return cannot(format!("no part {} under pool/ or lifted/ at {}", j.part, j.at));
    };
    let clause = field(&base.join(format!("specs/{}.toml", binds.trim_start_matches("SPEC."))), "clause").unwrap_or_else(|| format!("(no clause found for {binds})"));

    // before spending anything: that one test on the jig as the commit has it, and it must be green
    let jig = Jig::from_env();
    say(quiet, &format!("running {} on the jig at {}, to see that it is green", j.test, j.at));
    let before = match jig.run(&j.at, &j.test, None) {
        Ok(b) => b,
        Err(why) => return cannot(why),
    };
    let own = judge::lines_of(&before, std::slice::from_ref(&code));
    let Some(green) = own.iter().find(|l| l.trim_start().starts_with("PASS  ")).filter(|_| !own.iter().any(|l| l.trim_start().starts_with("FAIL  "))) else {
        let line = own.first().map(|l| l.trim_start().to_string()).unwrap_or_else(|| "it printed no line".into());
        eprintln!("tester: {code} is not green at {}: nothing to break ({line})", j.at);
        let _ = fs::remove_dir_all(&dir);
        return (2, Outcome::NotGreen(line));
    };
    let _ = fs::write(dir.join("before.txt"), &before);
    let first = format!(
        "The part: {}, in {home}\n\nThe test, tests/{}.toml, which is green:\n\n{}\nThe spec clause it checks, {binds}:\n\n{clause}\n\nWhat it printed when it ran:\n\n{}\n\nChange at most {} line(s) of the part so that it no longer does what the clause says, and still builds.  Hand it in with submit_break.\n",
        j.part,
        j.test,
        fs::read_to_string(&test_file).unwrap_or_default(),
        green.trim_start(),
        j.max_lines
    );
    let m = Model {
        gear: 1,
        name: j.model.clone(),
        url: std::env::var("OLLAMA_URL").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "http://localhost:11434".into()),
        num_ctx: j.num_ctx,
        max_tokens: j.max_tokens,
        think_cap: j.think_tokens,
        timeout: Duration::from_secs(1800),
        cache: false,
    };
    let mut b = Breaker {
        j,
        dir: dir.clone(),
        base: base.clone(),
        work,
        home,
        touched: vec![],
        code: code.clone(),
        jig: &jig,
        quiet,
        budget: j.num_ctx * j.room_share / 100,
        est: room::Estimate::default(),
        system: system.clone(),
        folded: 0,
        hand: 0,
        refused: 0,
        no_builds: 0,
        lines: 0,
        result: "none".into(),
        said: String::new(),
        breaker_said: String::new(),
        jig_down: None,
    };
    say(quiet, &format!("handing {} of {} to {}, {} calls, to break", j.test, j.part, j.model, j.max_turns));
    let r = react::run(&m, None, &system, &first, j.max_turns as u32, &mut b);
    let (ended, why, unreachable) = match &r.ended {
        Ended::Finished(how, why) => (how.clone(), why.clone(), false),
        Ended::Turns => ("turns".into(), format!("more than {} calls", j.max_turns), false),
        Ended::Room => ("room".into(), format!("the conversation outgrew the model's context ({} tokens) on call {}", j.num_ctx, r.calls), false),
        Ended::Stopped(why) => ("stopped".into(), why.clone(), false),
        Ended::Unreachable { first_call, why } => ("unreachable".into(), format!("call {}: {why}", r.calls), *first_call),
        Ended::Error(why) => ("error".into(), format!("call {}: {why}", r.calls), false),
        Ended::Halted(how, why) => (how.clone(), why.clone(), false),
    };
    if unreachable {
        return cannot(why);
    }
    let _ = fs::write(dir.join("transcript.json"), serde_json::to_string_pretty(&json!({"system": system, "messages": r.messages})).unwrap_or_default());
    let seconds = start.elapsed().as_secs();
    let run_toml = format!(
        "bench        = \"agent\"\nkind         = \"break\"\njob          = {}\ntest         = {}\npart         = {}\nat           = \"{}\"\ntry          = {}\nmodel        = {}\nnum_ctx      = {}\nprompt       = \"{}\"\nprompt_print = \"{}\"\nresult       = \"{}\"\nended        = \"{}\"\nwhy          = {}\nsaid         = {}\nbreaker_said = {}\ncalls        = {}\nbreaks_run   = {}\nrefused      = {}\nno_builds    = {}\nlines        = {}\nmax_lines    = {}\ntokens_in    = {}\ntokens_out   = {}\npeak_context = {}\nfolded_chars = {}\nseconds      = {}\n",
        toml_string(&j.job, 64), toml_string(&j.test, 128), toml_string(&j.part, 128), j.at, j.try_, toml_string(&recorded, 160), j.num_ctx, j.prompt, print,
        b.result, ended, toml_string(&why, 500), toml_string(&b.said, 400), toml_string(&b.breaker_said, 400), r.calls, b.hand, b.refused, b.no_builds, b.lines, j.max_lines,
        r.tokens_in, r.tokens_out, r.peak, b.folded, seconds
    );
    let _ = fs::write(dir.join("run.toml"), run_toml);
    let kept = dir.join("break.diff");
    let output = if kept.exists() { kept } else { dir.join("output.txt") };
    if !output.exists() {
        let _ = fs::write(&output, "");
    }
    let item = format!("break-{}", j.test.split('@').next().unwrap_or("").replace('.', "-")).to_lowercase();
    let sitting = std::env::var("AGENT_SITTING").ok().filter(|s| !s.is_empty() && plain(s, "._-"));
    // runs/ knows caught and survived; a job with no verdict is a fail there, and says how it ended
    let recorded_as = if b.result == "none" { "fail" } else { b.result.as_str() };
    let recorded_ok = match runs.record(&item, &recorded, j.try_, r.tokens_in, r.tokens_out, recorded_as, b.lines, &dir.join("transcript.json"), &output, &j.at, &print, sitting.as_deref(), r.peak, &ended, "", r.calls as u64, seconds) {
        Ok(_) => true,
        Err(e) => {
            // the verdict stands; the record is what is missing, and the exit says so
            eprintln!("tester: the run could not be recorded in runs/ ({e}); its files are in {}", dir.display());
            false
        }
    };
    println!(
        "break {} of {}, try {}, {} at {}: {}{}; ended: {ended}; {} run on the jig, {} refused, {} did not build; {} line(s); {} calls",
        j.test, j.part, j.try_, j.prompt, j.at, b.result, if b.said.is_empty() { String::new() } else { format!(" ({})", runtime::model::cut(&b.said, 160)) }, b.hand, b.refused, b.no_builds, b.lines, r.calls
    );
    match b.result.as_str() {
        "caught" | "survived" => (if recorded_ok { 0 } else { 1 }, Outcome::Judged { how: b.result.clone(), line: b.said.trim_start().to_string(), dir }),
        _ => match b.jig_down {
            Some(why) => (2, Outcome::CannotRun(why)),
            None => (1, Outcome::NoVerdict(format!("ended: {ended}"))),
        },
    }
}
