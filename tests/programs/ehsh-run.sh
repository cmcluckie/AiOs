#!/bin/sh
# Probe for TST.ehsh.runs-cat@1, cat-status@1, unix-way@1 and still-echoes@1:
# ehSh at @2 runs another program, part 29.  The ehsh-cat flavor (petition 0018)
# boots ehSh with Berkeley's cat beside it; a fresh Minix disk gets the files
# one, two and big the way tests/programs/cat.sh puts them there.  The lines are
# typed on the console, then Ctrl+D; what ehSh puts there must be exactly what
# bash 3.2.57 wrote for the same lines, running the same cat (out/cat/cat.bin)
# on the same file, recorded in tests/fixtures/ehsh/*.bash-3.2.57.out with
# `env -i PATH=DIR bash < X.in > X.out 2>&1` in a DIR holding cat and one
# (findings 0089), then the kernel's "exit N" with bash's status.  One mode per test:
#   runs-cat      cat one, echo after: TST.ehsh.runs-cat@1
#   cat-status    cat none one, exit: cat's complaint and the file, then exit 1,
#                 cat's status taken as ehSh's: TST.ehsh.cat-status@1
#   unix-way      ehSh at @2 on this host's Linux under strace, cat one: ehSh's
#                 own process calls fork, its copy execve, and ehSh wait4, and
#                 nothing else but read, write and exit; and the build compiled
#                 core from source and linked nothing else: TST.ehsh.unix-way@1
#   still-echoes  @2, typed echo.in, exit.in and exit-mid.in: what @1 prints,
#                 bash 3.2.57's: TST.ehsh.still-echoes@1
# Exit 0 green, 1 red, 2 this host cannot run it (no QEMU, cargo, mkfs.minix, strace).
set -u
cd "$(dirname "$0")/../.."
mode=${1:-}
command -v qemu-system-x86_64 > /dev/null && command -v mkfs.minix > /dev/null || { echo "no QEMU or mkfs.minix here"; exit 2; }
( cd pool/PART.ehsh@1 && cargo --version > /dev/null 2>&1 ) || { echo "no cargo here"; exit 2; }
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
fail() { echo "$*"; exit 1; }
F=tests/fixtures/ehsh
sh jig/aios build ehsh-cat > "$t/build" 2>&1 || fail "the ehsh-cat flavor does not build: $(tail -1 "$t/build")"
[ -f pool/PART.ehsh@2/Cargo.toml ] || fail "there is no PART.ehsh@2"
disk() {	# a fresh disk with one, two and big on it, as tests/programs/cat.sh makes it
	sh jig/aios build editor > "$t/build" 2>&1 || fail "the editor flavor does not build: $(tail -1 "$t/build")"
	L=pool/PART.loader@8
	CF="-m32 -std=c11 -ffreestanding -fno-pic -fno-pie -fno-stack-protector -fno-builtin -fno-asynchronous-unwind-tables -mno-sse -mno-mmx -mno-red-zone -mgeneral-regs-only -nostdlib -nostdinc -O2 -Wall -Wextra -Werror"
	gcc $CF -I $L -c -o "$t/files.o" tests/programs/catfiles.c && gcc $CF -static -no-pie -nostartfiles -Wl,--build-id=none -Wl,-z,noexecstack -T $L/program.ld -o "$t/files.bin" "$t/files.o" || fail "the file writer does not build"
	truncate -s 1M "$t/disk"; mkfs.minix -1 -n 14 "$t/disk" > /dev/null
	AIOS_DISK="$t/disk" timeout 60 sh pool/MACHINE.serial-disk@1/machine.sh out/editor/loader.elf "$t/files.bin" < /dev/null > "$t/files.out" 2> /dev/null
	grep -q "^files written" "$t/files.out" || fail "the files were not put on the disk: $(head -1 "$t/files.out")"
}
run() {	# NAME STATUS: type NAME.in and Ctrl+D into the ehsh-cat flavor; want bash's answer, then exit STATUS
	{ cat "$F/$1.in"; printf '\004'; } > "$t/in"
	AIOS_DISK="$t/disk" timeout 150 sh pool/MACHINE.serial-disk@2/machine.sh out/ehsh-cat/loader.elf "out/ehsh-cat/$(cat out/ehsh-cat/program).bin" < "$t/in" > "$t/got" 2> /dev/null
	[ $? -ne 124 ] || fail "ehsh ($1): still running after 150 s"
	{ cat "$F/$1.bash-3.2.57.out"; echo "exit $2"; } > "$t/want"
	cmp -s "$t/got" "$t/want" || fail "ehsh ($1): not bash 3.2.57's answer: got $(wc -c < "$t/got") bytes, want $(wc -c < "$t/want"): $(cmp "$t/got" "$t/want" 2>&1 | head -1); got: $(head -c 200 "$t/got" | tr '\n' '|')"
	echo "ehsh ($1): $(wc -c < "$t/want" | tr -d ' ') bytes on the console, bash 3.2.57's exactly, then exit $2"
}
case "$mode" in
runs-cat)     disk; run runs-cat 0 ;;
cat-status)   disk; run cat-status 1 ;;
still-echoes) disk; run echo 0; run exit 3; run exit-mid 4 ;;
unix-way)
	command -v strace > /dev/null || { echo "no strace here"; exit 2; }
	b=out/ehsh-cat/rust/i586-unknown-linux-musl/release/ehsh
	[ -x "$b" ] || fail "the ehsh-cat flavor built no ehsh at @2"
	mkdir "$t/d"; cp out/cat/cat.bin "$t/d/cat"; printf 'the first file\nsecond line of it\n' > "$t/d/one"
	( cd "$t/d" && strace -f -qq -o "$t/trace" "$OLDPWD/$b" < "$OLDPWD/$F/runs-cat.in" > "$t/out" 2>&1 )
	me=$(sed -n '1s/^\([0-9]*\) .*/\1/p' "$t/trace")
	kid=$(sed -n "s/^$me *fork() *= *\([0-9][0-9]*\)$/\1/p" "$t/trace" | head -1)
	[ -n "$kid" ] || fail "ehSh did not fork"
	grep -Eq "^$kid +execve\(\"[^\"]*cat\"" "$t/trace" || fail "ehSh's copy did not execve cat"
	grep -Eq "^$me +wait4\($kid," "$t/trace" || fail "ehSh did not wait4 for its copy"
	other=$(sed -n "s/^$me *\([a-z_0-9]*\)(.*/\1/p" "$t/trace" | sort -u | grep -vx -e read -e write -e exit -e fork -e wait4 -e execve)
	[ -z "$other" ] || fail "ehSh asks for more than read, write, exit, fork and wait4: $(echo $other)"
	log=out/ehsh-cat/ehsh.cargo.log
	grep -q 'Compiling core .*rustlib/src' "$log" || fail "core was not compiled from source in this build"
	echo "ehSh: fork, execve in the copy, wait4 for it, and read, write and exit; core compiled from source" ;;
*)	fail "unknown mode '$mode'" ;;
esac
