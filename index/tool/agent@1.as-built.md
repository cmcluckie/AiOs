# TOOL.agent@1 as built

Hand-derived from agent/ on 2026-10-29.  The layered mechanic (findings 0027), in
Rust (item 9): a runtime that knows nothing of AiOs, and the director and builder
program on top of it.  Not built yet: the prompt trial, the mentor and its log,
the shift log, and the track-record check.

## What it does
The runtime (agent/runtime), ported from CivicCanada as logic (agent/origin.toml):
- react: the ReAct loop.  System prompt for the role, first message for the job;
  calls capped; a call whose arguments cannot be read answered, not fatal; one
  reminder on a stop without a tool; a full context told from a reply cut at its
  limit; hooks before each call (room, money, time), for each tool, after each
  turn, and with the tokens after each reply.
- model: one call.  Gear 1 is Ollama's chat API, the reply read as it streams so
  thinking past its cap is stopped and the turn asked again with thinking off
  (SPEC.agent.8); gear 2 is Bedrock's Converse API, the conversation handed over
  in Converse's shape and back in Ollama's.
- sigv4: AWS Signature Version 4 for Bedrock, checked against AWS's published
  examples.
- room: tokens as characters over four, calibrated after each call by the
  model's own count of what was sent (SPEC.agent.9); a tool answer cut at a limit
  with CivicCanada's marker; the oldest tool answers dropped past a budget that
  counts the system prompt and tools too, the newest four kept.
- prompts: the prompt library, NAME@N.txt, with git's fingerprint for each;
  every version kept (director@1 and @2, builder@1 and @2, SPEC.agent.10).
- money: prices per million tokens from a price list, and the month's room asked
  of a command the caller names.
- transport: reqwest, or with the `fake` feature saved replies (tests only).

The program (agent/mechanic, the `agent` command):
- `agent note JOB TRY TOKENS SECONDS [FILE...]` (SPEC.agent.1): jig/test's output
  in, the result note out.
- `agent plan FILE` (SPEC.agent.2): a part plan checked, every field named when
  refused, written back with its defaults.
- `agent chat MODEL NUM_CTX MAX_TOKENS` (SPEC.agent.3, SPEC.agent.6): one call;
  AGENT_GEAR=2 for Bedrock.
- `agent build JOB` (SPEC.agent.4): one builder.  A copy of the repo at the job's
  commit (git archive, without runs/ and out/); the suite run on the jig first and
  the test must be red; then the loop with look (list, read, find, on its own
  working copy; every look says why; answers cut at 8000 characters), edit_file
  (one exact edit on disk) and submit_fix (what is on disk, and any whole files
  given; the paths checked before anything is written: existing files of one
  part under pool/, every part of the path a name).  However the run ends
  without a pass, the program hands in what is on disk and runs the tests, so
  every run has a result note (SPEC.agent.8).  The judge sends the fix to the jig as a tar into one ssh
  command and takes the suite's output back; a pass needs the red test to print
  PASS and no FAIL, and every test green before to print PASS and no FAIL.  A
  paid builder asks the job's share and the month's cap before each call; a job
  stops at its deadline.  Writes out/agent/JOB-tryN/ and records the run with
  jig/runs (bench, peak context, ended, calls, seconds).  Its note also says its
  calls, its peak context and its wall minutes (SPEC.agent.11).
- `agent build JOB` with `exam = ITEM` in place of `test` (SPEC.agent.12): a
  lifter.  It is shown what jig/sit shows a model sitting the item (the question,
  the C file to write, the fixed header) and nothing of the repo; its tools are
  read_linux (jig/reader on the jig over ssh, each read with a why, the command
  and every argument checked before anything is sent), write_file (only the
  file the item asks for) and submit_lift (the item's tests on the jig at the
  job's commit with the lift in the hand lift's place; every one must print
  PASS).  Before any call, the hand lift must pass those tests.  Recorded under
  the item's name, as jig/sit records a sitting.  A part plan with `exam = ITEM`
  in place of `tests` gives its director's jobs the item.  A hand-in that fails is
  answered with the failing test's line and what jig/test printed just before it,
  the compiler's and the linker's words when the build failed: the last 15
  lines, at most 1,500 characters (decision 0111).  The lifter's first message
  also shows each of the item's tests: its red_when, its runner, its check under
  tests/expected/, every file under tests/ its runner names (decision 0114),
  and the machine its runner's flavor boots, from that machine's as-built spec
  (decision 0117).
  A job with `start = RUN` begins with that run's file already written and shows
  it with the line its tests said; on an exam plan the director's jobs after the
  first name the last job's run as start (decision 0114).
- `agent count MODEL FILE...`: the model's own count of each file, from Ollama;
  `agent estimate CALIBRATION COUNTED FILE`: the calibrated estimate (SPEC.agent.9).
- `agent direct PLAN` (SPEC.agent.5): one director.  Tools job, search_log,
  search_prompts, ask, done.  The program keeps the tries, the minutes (passed to
  each builder as its deadline), the part's dollars and the stuck rule (the same
  failures on the same test, or no drop), takes done only from the notes, and
  folds the director's older turns into a standing written from its log.  Writes
  out/agent/PART/ (log.md, jobs/, director.json, report.md, question.md when it
  stops) and records the director's own run, with its calls and wall seconds.
  To each note it is shown it adds its own peak context as of that job.

## Every syscall or hardware access
Files under its out folder and the repo it is given.  Child processes, each with
its arguments as separate words and no shell between: git and tar for the copy
(through `sh -c` with the values as arguments, never in the script), diff, tar and
ssh for the judge and the reader, jig/runs, and itself as a builder.  The only
strings that reach a shell are the two commands ssh runs on the jig, the judge's
and the reader's, built only from values checked to be letters, digits and a few
marks.  The network only through transport.rs.

## Every symbol it imports
The Rust standard library; serde, serde_json and toml; reqwest (blocking, rustls
with ring) for HTTP; hmac, sha2, sha1 and hex for the signing and the
fingerprint.  111 crates in all on Linux, pinned by agent/Cargo.lock.

## Every byte it writes anywhere
Standard output: each command's result.  Standard error: one line a step unless
AGENT_QUIET.  Files: out/agent/, and one run in runs/ per builder and director.
On the jig, only the throwaway folder its ssh command makes and removes.

## Size
4066 lines of Rust: the runtime 1291 (model 382, react 303, sigv4 177, room 148,
transport 131, money 84, prompts 59, lib 7), the program 2775 (build 619, direct
538, lift 525, judge 244, plan 212, main 204, look 148, record 130, note 90,
stuck 58, util 7).  Built
with warnings as errors; `sh agent/make` in WSL builds out/agent/agent.

## The breaker (added 2026-11-30, findings 0077; moved to the tester's program 2026-12-05, findings 0080)
Since findings 0080 this is `tester break JOB`, in the tester's own program
(agent/tester/src/brk.rs), described in index/tool/tester@1.as-built.md; what
follows is unchanged.  `agent break JOB` was a builder pointed the other way (then agent/mechanic/src/brk.rs,
prompts/breaker@1.txt).  The job names one part and one test of it.  The
program copies the repo at the job's commit twice, runs that one test on the
jig, and refuses the job before any call unless the test's own line is PASS.
The breaker has three tools: look and edit_file, as a builder's, and
submit_break (a reason, and optionally whole files).  A break is refused and
not run when it has no reason, names a file that is not already in the part's
folder under pool/ or lifted/, changes nothing, or changes more than max_lines
lines (2), counted per file as the more of the lines taken out and put in; the
copy is then put back as the commit has it.  Otherwise the changed files go to
the jig over the commit and that one test is run.  The test's own line gives
the verdict: FAIL is caught and PASS is survived, either ending the job; a FAIL
that says the copy does not build is not a break, is counted, and goes back to
the breaker.  The run's folder keeps break.diff, suite.txt, the transcript and
run.toml (result caught, survived or none; said, the test's line; breaker_said,
the breaker's reason; calls, breaks_run, refused, no_builds, lines).  It is
recorded with jig/runs as item break-TEST.  Exit 0 a verdict, 1 none, 2 cannot
run here.  Gear 1 only.  It touches nothing but its own folder under out/ and,
through ssh, a temporary directory on the jig.
