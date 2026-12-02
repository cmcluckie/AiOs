# TOOL.tester@1 as built

Hand-derived from jig/test and jig/mutate on 2026-11-30.  A scaffold: two shell
scripts on the jig standing in for the tester (design.md's agents table:
manufacture failures before the world does; may run anything in the shadow,
fuzz, mutate, write tests; may not touch the live copy).  Of those it runs
tests and applies breakages from a list.  It does not think of a breakage, fuzz,
write a test, or have a shadow copy.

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

## What it touches
The repo, read; a copy of it under a temporary directory, written; whatever each
test's runner touches (QEMU, KVM, cargo).  No network.

## Size
jig/mutate: 83 lines.  jig/test is the larger and is described by what its
tests ask of it; it has no as-built spec of its own yet.
