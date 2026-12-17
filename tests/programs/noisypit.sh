#!/bin/sh
# Probe for TST.timer.noisy@1: the lifted 8254 measurement, built unchanged for
# 32-bit x86 beside a checker that plays the 8254 and the counter (see
# tests/fixtures/noisypit/check.c), and run on the jig itself (a host program, not
# AiOs).  Exit 0 green, 1 red, 2 this host cannot build or run it.
set -u
cd "$(dirname "$0")/../.."
part=lifted/PART.timer.tsc-pit@2
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
${CC:-gcc} -m32 -O2 -I "$part" -o "$t/check" tests/fixtures/noisypit/check.c "$part/tsccal.c" 2> "$t/err" || {
	grep -q "tsccal.c" "$t/err" && { echo "the part does not build: $(grep -m1 error "$t/err")"; exit 1; }
	echo "cannot build a 32-bit program here: $(head -1 "$t/err")"; exit 2; }
"$t/check" > "$t/out" 2>&1; rc=$?
[ $rc -le 2 ] || { echo "cannot run a 32-bit program here (exit $rc)"; exit 2; }
cat "$t/out"
exit $rc
