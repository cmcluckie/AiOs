#!/bin/sh
# Probe for TST.tester.counts@1 (SPEC.tester.1@1): jig/mutate says a breakage was
# caught only when the test ran and failed.  A toy repo with one part and a toy
# jig/test that answers for six tests: one that catches the breakage, one that
# cannot (decoration), one this host cannot run (SKIP), one that prints no line
# at all, one whose copy does not build, and one that fails beside another
# test's PASS, so a verdict read from "is there a PASS anywhere" shows.  The real jig/mutate is run there, from the outside.
# Until findings 0075 a skipped test's breakages were counted as caught: the
# agent's tests, skipped on the jig, read KILLED in every addendum.
set -u
fail() { echo "$1"; exit 1; }
here=$(cd "$(dirname "$0")/../.." && pwd)
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
a="$t/toy"; mkdir -p "$a/jig" "$a/tests" "$a/pool"
cp "$here/jig/mutate" "$a/jig/mutate"
printf 'int answer = 42;\n' > "$a/pool/x.c"
cat > "$a/jig/test" <<'TOY'
#!/bin/sh
f=pool/x.c
case "${1:-}" in
toy.caught@1) if grep -q 'answer = 42' $f; then echo "PASS  TST.toy.caught@1  0s  42"; else echo "FAIL  TST.toy.caught@1  0s  the answer is not 42"; exit 1; fi ;;
toy.blind@1)  echo "PASS  TST.toy.blind@1  0s  it never looks" ;;
toy.away@1)   echo "SKIP  TST.toy.away@1  needs a thing this host does not have" ;;
toy.broke@1)  echo "FAIL  TST.toy.broke@1  0s  build of toy failed"; exit 1 ;;
toy.short@1)  echo "FAIL  TST.toy.short@1  0s  cc1: all warnings being treated as errors build failed"; exit 1 ;;
toy.own@1)    echo "PASS  TST.toy.beside@1  0s  another test, green"; echo "FAIL  TST.toy.own@1  0s  red, beside a green one"; exit 1 ;;
toy.gone@1)   ;;
esac
TOY
list() { printf '%s\n' "$@" > "$a/tests/mutations.txt"; }
m() { (cd "$a" && AIOS_COMMIT=toy sh jig/mutate > "$t/out" 2>&1); rc=$?; }
line() { grep -c "^$1  *$2  " "$t/out"; }

if [ "${1:-}" = patch ]; then
	# TST.tester.patch@1 (SPEC.tester.2@1): a line may name a saved diff, as a breaker
	# hands one in, where a hand-written line has a sed expression (findings 0077)
	mkdir -p "$a/tests/breaks"
	printf -- '--- a/pool/x.c\n+++ b/pool/x.c\n@@ -1 +1 @@\n-int answer = 42;\n+int answer = 41;\n' > "$a/tests/breaks/x-41.diff"
	printf -- '--- a/pool/x.c\n+++ b/pool/x.c\n@@ -1 +1 @@\n-int answer = 7;\n+int answer = 8;\n' > "$a/tests/breaks/stale.diff"
	cp "$a/tests/breaks/x-41.diff" "$a/elsewhere.diff"
	list 'toy.caught@1 | red | pool/x.c | patch tests/breaks/x-41.diff | the answer changed, by a saved diff' \
	     'toy.blind@1 | red | pool/x.c | patch tests/breaks/x-41.diff | the same diff, and nothing looks' \
	     'toy.caught@1 | red | pool/x.c | patch tests/breaks/stale.diff | a diff the file has moved on from' \
	     'toy.caught@1 | red | pool/x.c | patch elsewhere.diff | a diff kept somewhere else' \
	     'toy.caught@1 | red | pool/x.c | patch tests/breaks/../../elsewhere.diff | a diff reached by climbing out' \
	     'toy.caught@1 | red | pool/x.c | patch tests/breaks/none.diff | a diff that is not there'
	m
	[ "$(line KILLED 'toy.caught@1')" -eq 1 ] || fail "a saved diff the test caught is not KILLED: $(grep 'toy.caught' "$t/out" | head -1)"
	[ "$(line SURVIVED 'toy.blind@1')" -eq 1 ] || fail "a saved diff a green test missed is not SURVIVED: $(grep 'toy.blind' "$t/out")"
	grep -q '^NO-OP  *toy.caught@1  a diff the file has moved on from  (the patch does not apply' "$t/out" || fail "a diff that no longer applies is not a NO-OP that says so"
	[ "$(grep -c '^NO-OP  *toy.caught@1  a diff .*(a patch is a file under tests/breaks/)' "$t/out")" -eq 2 ] || fail "a diff outside tests/breaks/ was applied, or not said to be refused: $(grep -c 'a patch is a file' "$t/out")"
	grep -q '^NO-OP  *toy.caught@1  a diff that is not there  (the patch does not apply' "$t/out" || fail "a diff that is not there is not a NO-OP"
	[ "$(tail -1 "$t/out")" = '# 1 killed, 1 survived unexpectedly, 0 known survivors, 4 no-ops, 0 no-builds, 0 skipped (not tried here), 0 not run' ] || fail "the count is not the lines: $(tail -1 "$t/out")"
	printf 'int answer = 42;\n' | cmp -s - "$a/pool/x.c" || fail "a saved diff was put on the repo itself, not the copy"
	echo "a saved diff is applied to the copy and judged like any breakage; one that does not apply, is not there or is outside tests/breaks/ is a NO-OP that says so"
	exit 0
fi

# every kind at once: only the test that ran and failed is KILLED
list 'toy.caught@1 | red | pool/x.c | s/42/41/ | the answer changed' \
     'toy.blind@1 | red | pool/x.c | s/42/41/ | the answer changed, and nothing looks' \
     'toy.away@1 | red | pool/x.c | s/42/41/ | the answer changed, where the test cannot run' \
     'toy.gone@1 | red | pool/x.c | s/42/41/ | the answer changed, for a test that is not there' \
     'toy.broke@1 | red | pool/x.c | s/42/41/ | the answer changed, and the copy does not build' \
     'toy.short@1 | red | pool/x.c | s/42/41/ | the answer changed, and the test says its build had failed, in the words most runners use' \
     'toy.own@1 | red | pool/x.c | s/42/41/ | the answer changed, and the test fails beside another that passes' \
     'toy.caught@1 | red | pool/x.c | s/43/44/ | a change that changes nothing'
m
[ "$(line KILLED 'toy.away@1')" -eq 0 ] || fail "a breakage of a test that was skipped is counted as caught (KILLED): the test never ran"
[ "$(line KILLED 'toy.caught@1')" -eq 1 ] || fail "a breakage the test caught is not KILLED: $(grep 'toy.caught' "$t/out" | head -2 | tr '\n' ' ')"
[ "$(line KILLED 'toy.own@1')" -eq 1 ] || fail "a test that failed beside another test's PASS is not KILLED: the verdict was not read from its own line: $(grep 'toy.own' "$t/out")"
[ "$(line SKIPPED 'toy.away@1')" -eq 1 ] || fail "a breakage of a skipped test is not said to be SKIPPED: $(grep 'toy.away' "$t/out")"
[ "$(line KILLED 'toy.gone@1')" -eq 0 ] && [ "$(line NOT-RUN 'toy.gone@1')" -eq 1 ] || fail "a test that printed no line is not NOT-RUN: $(grep 'toy.gone' "$t/out")"
[ "$(line SURVIVED 'toy.blind@1')" -eq 1 ] && grep -q '^SURVIVED  *toy.blind@1 .*decoration' "$t/out" || fail "a breakage a green test missed is not SURVIVED, decoration: $(grep 'toy.blind' "$t/out")"
[ "$(line NO-BUILD 'toy.broke@1')" -eq 1 ] || fail "a copy that would not compile is not NO-BUILD"
[ "$(line NO-BUILD 'toy.short@1')" -eq 1 ] || fail "a copy whose test says its build had failed is not NO-BUILD (findings 0081)"
[ "$(line NO-OP 'toy.caught@1')" -eq 1 ] || fail "a change that changes nothing is not NO-OP"
want='# 2 killed, 1 survived unexpectedly, 0 known survivors, 1 no-ops, 2 no-builds, 1 skipped (not tried here), 1 not run'
[ "$(tail -1 "$t/out")" = "$want" ] || fail "the count is not the lines: $(tail -1 "$t/out")"
[ $rc -ne 0 ] || fail "a run with a survivor, a no-op, a no-build and a test not run ended green"
cmp -s "$t/out" "$a/tests/mutations-results.txt" 2> /dev/null && fail "the results file has no heading"
grep -q '^SKIPPED  *toy.away@1  ' "$a/tests/mutations-results.txt" || fail "the results file does not keep the skipped line"

# a skipped breakage is not a failure of the run, and not a success of the test
list 'toy.caught@1 | red | pool/x.c | s/42/41/ | the answer changed' \
     'toy.away@1 | red | pool/x.c | s/42/41/ | the answer changed, where the test cannot run'
m
[ $rc -eq 0 ] || fail "a run with one caught and one skipped ended red: $(tail -1 "$t/out")"
[ "$(tail -1 "$t/out")" = '# 1 killed, 0 survived unexpectedly, 0 known survivors, 0 no-ops, 0 no-builds, 1 skipped (not tried here), 0 not run' ] || fail "one caught and one skipped are counted as: $(tail -1 "$t/out")"

# a test not run at all turns the run red by itself
list 'toy.gone@1 | red | pool/x.c | s/42/41/ | the answer changed, for a test that is not there'
m
[ $rc -ne 0 ] || fail "a breakage of a test that printed no line ended the run green"

# a known survivor is still a known survivor
list 'toy.blind@1 | survives | pool/x.c | s/42/41/ | a gap written down'
m
[ $rc -eq 0 ] && grep -q '^SURVIVED  *toy.blind@1 .*(known, written down)' "$t/out" || fail "a survivor that was expected is not said to be known: $(grep toy.blind "$t/out")"
echo "caught only when the test ran and failed: a skipped test is SKIPPED, one with no line NOT-RUN, a green one SURVIVED; the count is the lines"
