# TOOL.tester@1 as built

Hand-derived from jig/test and jig/mutate on 2026-11-30; the tester's own program
added 2026-12-05 (findings 0080); checked again against agent/ at 0769270 on
2026-12-20, when the breaker's clause moved here from TOOL.agent@1.  Still a
scaffold: two shell scripts on the jig and a program in WSL, standing in for the
tester (design.md's agents table: manufacture failures before the world does;
may run anything in the shadow, fuzz, mutate, write tests; may not touch the
live copy).  Of those it runs tests, applies breakages from a list, and has a
model think of breakages and judges them on the jig.  It does not fuzz, write a
test, or have a shadow copy, and it never decides that a break that got past is
a hole: that is a person's call (findings 0082, 0085).

## jig/test
`sh jig/test [PREFIX...]` runs every test in tests/*.toml, or those whose file
name starts with a prefix, by the runner each names, and prints one line each:
`PASS  CODE  TIME  WHAT`, `FAIL  CODE  TIME  WHY` or `SKIP  CODE  WHY`.  A test
with no runner, a retired test, and a test whose runner exits 2 (it cannot run
on this host: no KVM, no cargo, no strace) are SKIP, never PASS.  A full run
writes tests/results.txt.  Exit 0 only when nothing failed.

## jig/mutate
`sh jig/mutate [PREFIX]` takes each line of tests/mutations.txt (a test, red or
survives, a file, one sed expression, a sentence), copies the repo without out/
and .git, applies the expression to the file in the copy, and runs that one test
there with jig/test.  The working tree is never touched.  It prints one line for
each, the verdict read from the test's own line in what jig/test printed:

| line | when |
|---|---|
| KILLED | the test printed FAIL |
| SURVIVED | the test printed PASS: decoration, or a known gap when the list says survives |
| SKIPPED | the test printed SKIP: not tried here, never counted as caught |
| NOT-RUN | jig/test printed no line for the test |
| NO-OP | the expression changed nothing |
| NO-BUILD | the copy did not build, so a red proves nothing |

A line's fourth field may be `patch FILE` where others have a sed expression:
a saved diff under tests/breaks/, put on the copy with git apply; one that does
not apply, is not there or is outside tests/breaks/ is a NO-OP that says so.

A full run writes tests/mutations-results.txt, ending with the counts.  Exit 0
only when there is no unexpected survivor, no-op, no-build or test not run.  A
skipped breakage does not fail the run and is counted on its own.

Since findings 0080 the copy's files are all dated when it is made (tar -m), so a
build cache that goes by dates cannot carry one breakage's file into the next.

## The tester's own program (added 2026-12-05, findings 0080)
`tester`, built in WSL with `sh agent/make` into out/agent/tester, apart from
the mechanic's program (agent/tester, 705 lines of its own).  It shares two
crates with the mechanic: runtime, which calls a model and knows nothing of
AiOs, and jigside (agent/jigside, 646 lines: the judge that runs tests on the
jig over ssh and reads their lines, the look, the run records, small helpers),
which holds no prompt and no part plan.  Two commands:

- `tester break JOB`: one breaker on one green test of one part, as described in
  index/tool/agent@1.as-built.md under "The breaker" (agent/tester/src/brk.rs).
- `tester sweep FILE` (agent/tester/src/sweep.rs): FILE names the sweep, the
  commit, the breaker's prompt and model and their limits, and a list of tests.
  For each test not already in the tally (out/agent/sweep-NAME/tally.txt) it
  reads the test's file at the commit.  A test that isolates no part is
  NOT-A-PART, with no call.  Otherwise a breaker's job is made from the sweep's
  keys and run.  Not green on the jig: NOT-GREEN, with the test's line and no
  call.  No break judged: NONE.  Caught: CAUGHT, with the test's line.
  Survived: the whole suite is run on the jig without a break (once a sweep)
  and with this one; the first test red with it and not without it makes it
  ELSEWHERE, naming that test; none makes it a HOLE.  Each judged break's diff
  is kept under breaks/.  One line is appended to the tally per test, as it
  goes.  When the jig, the repo or the job cannot be used the sweep stops with
  nothing written for that test, exit 2, and a second run goes on from there.
  It ends with one line of counts.  Exit 0 when the list is done.

## What it touches
The repo, read; a copy of it under a temporary directory, written; whatever each
test's runner touches (QEMU, KVM, cargo).  No network.

## Size
jig/mutate: 87 lines.  The tester's program: 705 lines of Rust (brk 525, sweep
149, main 31), on jigside's 646 and the runtime's.  jig/test is the larger and is described by what its
tests ask of it; it has no as-built spec of its own yet.
