#!/bin/sh
# Probe for TST.ehsh.*@1: ehSh, AiOs's own shell, on the ehSh flavor's machine, held
# byte for byte to bash 3.2.57.  The lines are typed on the console, then Ctrl+D;
# what ehSh puts on the console must be exactly what bash 3.2.57 wrote for the same
# lines (tests/fixtures/ehsh/*.bash-3.2.57.out, recorded from bash 3.2.57 built
# unchanged for i386; findings 0088), then the kernel's "exit N" with bash's status.
# One mode per test:
#   echo      the eleven echo lines: TST.ehsh.echo-like-bash@1
#   exit      echo before, exit 3, echo after: TST.ehsh.exit@1
#   exit-mid  echo one; exit 4; echo two, then echo three: TST.ehsh.exit-mid-line@1
#   calls     ehSh on this host's Linux under strace, the echo lines and exit 3:
#             nothing but read, write and exit; and the build compiled core and
#             compiler_builtins from source and linked nothing else: TST.ehsh.three-calls@1
#   memory    the same, under strace: no brk, mmap or mmap2, and the flavor's
#             kernel is PART.loader@10, cat's, unchanged: TST.ehsh.no-memory@1
# Exit 0 green, 1 red, 2 this host cannot run it (no QEMU, no cargo, no strace).
set -u
cd "$(dirname "$0")/../.."
mode=${1:-}
command -v qemu-system-x86_64 > /dev/null && command -v cargo > /dev/null || { echo "no QEMU or cargo here"; exit 2; }
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
fail() { echo "$*"; exit 1; }
F=tests/fixtures/ehsh
sh jig/aios build ehsh > "$t/build" 2>&1 || fail "the ehSh flavor does not build: $(tail -1 "$t/build")"
run() {	# NAME STATUS: type NAME.in and Ctrl+D; want bash's answer, then exit STATUS
	{ cat "$F/$1.in"; printf '\004'; } > "$t/in"
	timeout 90 sh pool/MACHINE.serial-only@1/machine.sh out/ehsh/loader.elf out/ehsh/ehsh.bin < "$t/in" > "$t/got" 2> /dev/null
	[ $? -ne 124 ] || fail "ehsh ($1): still running after 90 s"
	{ cat "$F/$1.bash-3.2.57.out"; echo "exit $2"; } > "$t/want"
	cmp -s "$t/got" "$t/want" || fail "ehsh ($1): not bash 3.2.57's answer: got $(wc -c < "$t/got") bytes, want $(wc -c < "$t/want"): $(cmp "$t/got" "$t/want" 2>&1 | head -1); got: $(head -c 160 "$t/got" | tr '\n' '|')"
	echo "ehsh ($1): $(wc -c < "$t/want" | tr -d ' ') bytes on the console, bash 3.2.57's exactly, then exit $2"
}
case "$mode" in
echo)     run echo 0 ;;
exit)     run exit 3 ;;
exit-mid) run exit-mid 4 ;;
calls)
	command -v strace > /dev/null || { echo "no strace here"; exit 2; }
	for x in echo exit; do strace -f -qq -o "$t/$x.trace" out/ehsh/ehsh.bin < "$F/$x.in" > /dev/null 2>&1; done
	other=$(sed -n 's/^[0-9]* *\([a-z_0-9]*\)(.*/\1/p' "$t"/*.trace | sort -u | grep -vx -e read -e write -e exit -e execve)
	[ -z "$other" ] || fail "ehsh asks for more than read, write and exit: $(echo $other)"
	log=out/ehsh/ehsh.cargo.log
	grep -Eq 'Compiling core .*rustlib/src' "$log" || fail "core was not compiled from source in this build"
	grep -Eq 'Compiling compiler_builtins .*rustlib/src' "$log" || fail "compiler_builtins was not compiled from source in this build"
	ext=$(grep -o -e '--extern [a-z_]*=[^ ]*' -e '[^ ]*\.rlib' -e '[^ ]*\.a\b' "$log" | grep -v "out/ehsh/rust/" | sort -u)
	[ -z "$ext" ] || fail "the build linked something it did not compile: $(echo $ext | head -c 200)"
	echo "ehsh: read, write and exit only (execve is this host starting it); core and compiler_builtins compiled from source; nothing else linked" ;;
memory)
	command -v strace > /dev/null || { echo "no strace here"; exit 2; }
	for x in echo exit; do strace -f -qq -o "$t/$x.trace" out/ehsh/ehsh.bin < "$F/$x.in" > /dev/null 2>&1; done
	asked=$(sed -n 's/^[0-9]* *\(brk\|mmap\|mmap2\)(.*/\1/p' "$t"/*.trace | sort -u)
	[ -z "$asked" ] || fail "ehsh asks for memory: $(echo $asked)"
	grep -q '^built flavor ehsh: PART.loader@10 ' "$t/build" || fail "the ehSh flavor's kernel is not PART.loader@10: $(tail -1 "$t/build")"
	echo "ehsh: no brk, mmap or mmap2; on PART.loader@10, cat's kernel" ;;
*)	fail "unknown mode '$mode'" ;;
esac
