#!/bin/sh
# Probe for TST.gate.elf-shares@1 and TST.gate.elf-heap-shares@1: car 3's ladder
# (findings 0051).  tests/programs/dragcalls.c, built as a static Linux program
# file with no C library, packed after the stopwatch into one archive, booted on
# the dragshare flavor's kernel (the sharing kernel with PART.gate@3) on its
# machine, and watched by the host's clock.  One mode per test:
#   hello   the Linux program prints "elf hello" and exits 0
#   heap    the Linux program takes 64 KiB and 4 KiB and gives them back in that
#           order, 20,000 times, and prints "order rounds 20000"
#   two     two Linux programs after the stopwatch.  Each takes all the memory
#           mmap2 will give it, says "filled" and how many blocks, and exits;
#           the second starts taking only after the first is gone.  Each has
#           its own room, so both must say the same number: one program
#           ending must not leave the next with its count (findings 0061)
#   float   a Linux program divides 1.0 by 3.0 in SSE and prints "float ok 8064":
#           it starts with every SSE exception masked, as Linux starts one
#           (MXCSR 0x1f80, 8064), and the x87 control word Linux gives (0x037f).
#           Packed twice, first in the archive and after the stopwatch, and both
#           must say so: the first program's start is set in another place in
#           the gate than every later one's (findings 0063, 0078)
#   xmm     two Linux programs after the stopwatch, each with its own pattern in
#           xmm0 to xmm7; the first counts to 60 million and exits, the second
#           to 200 million, and both print "xmm kept": a program that ends
#           leaves the next its own registers (findings 0063)
#   clock   a Linux program asks its CPU time with clock_gettime64 until two
#           seconds have gone by and prints "clock shape ok": the answer is two
#           64-bit numbers, seconds then nanoseconds, each with its top half
#           zero, as dragcalls.sh shape asks of a lone one (findings 0065)
#   stopped a Linux program that writes to address 4: the gate stops it alone,
#           with one Guru Meditation line, counted whatever program it names,
#           and no other line of the kernel's (findings 0078)
# Either way the stopwatch must tick at least two seconds, no program may be
# stopped, and the Linux program's line must be seen.  Exit 0 green, 1 red,
# 2 no QEMU.
#
# A red run says more than what was missing (findings 0055): the same archive is
# booted once more for two seconds under software emulation with QEMU's own
# record of every interrupt (-d int), and the last line printed says where the
# timer's ticks landed, which calls (int 0x80, by number) came from where, and
# the first faults, each by the top of its address (001xxxxx is AiOs's own
# programs' window), beside the address the Linux file asks to start at.
set -u
cd "$(dirname "$0")/../.."
mode=${1:-}
command -v qemu-system-x86_64 > /dev/null || { echo "no QEMU here"; exit 2; }
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
fail() { echo "$*"; exit 1; }
# seen: what QEMU saw the machine do, in one line, for a red run
seen() {
	real=$(command -v qemu-system-x86_64); mkdir -p "$t/bin"; mkfifo "$t/ints"
	{ echo '#!/bin/sh'; echo 'a=; skip=; for x in "$@"; do'
	  echo '	[ -n "$skip" ] && { skip=; continue; }'
	  echo '	case "$x" in -enable-kvm) continue ;; -cpu|-accel) skip=1; continue ;; esac'
	  echo '	a="$a $x"; done'
	  echo "exec $real \$a -accel tcg -d int -D $t/ints"; } > "$t/bin/qemu-system-x86_64"
	chmod +x "$t/bin/qemu-system-x86_64"
	awk '
	function hex(h,   n, i) { n = 0; h = tolower(h); for (i = 1; i <= length(h); i++) n = n * 16 + index("0123456789abcdef", substr(h, i, 1)) - 1; return n }
	/^ *[0-9]+: v=/ {
		v = substr($2, 3); pc = ""; cr2 = ""; eax = ""
		for (i = 3; i <= NF; i++) { if ($i ~ /^pc=/) pc = substr($i, length($i) - 7); if ($i ~ /^CR2=/) cr2 = substr($i, length($i) - 7); if ($i ~ /R_EAX\]=/) eax = substr($i, length($i) - 7) }
		at = substr(pc, 1, 3) "xxxxx"
		if (v == "80") { calls[at " " hex(eax)]++; where[at] = 1 }
		else if (v ~ /^[2-9a-f]/) { ticks[at]++; where[at] = 1 }
		else if (nf < 3) { faults = faults " fault " v " at " pc (cr2 != "" ? " touching " cr2 : "") ";"; nf++ }
	}
	END {
		for (w in where) {
			out = out " at " w ": " (ticks[w] + 0) " ticks"
			for (c in calls) { split(c, k, " "); if (k[1] == w) out = out ", call " k[2] " x" calls[c] }
			out = out ";"
		}
		print (out == "" && faults == "" ? " nothing: no tick, call or fault" : out faults)
	}' < "$t/ints" > "$t/seen" &
	PATH="$t/bin:$PATH" timeout 2 sh "pool/MACHINE.$machine/machine.sh" out/dragshare/loader.elf "$t/arc.bin" < /dev/null > /dev/null 2>&1
	wait
	entry=$(od -An -tx4 -j24 -N4 "$t/probe" | tr -d ' ')
	echo "seen under emulation in 2 s, by address:$(cat "$t/seen")  the Linux file asks to start at $entry"
}
red() { echo "$1"; seen; exit 1; }
case "$mode" in
hello) def=HELLO; want="elf hello" ;; heap) def=ORDER; want="order rounds 20000" ;;
two) def="FILL -DLATE"; want= ;;
clock) def=SHAPE; want="clock shape ok" ;;
float) def=FLOAT; want="float ok 8064" ;; xmm) def="XMM -DPAT=0x80 -DSPIN=200"; want="xmm kept" ;; stopped) def=TOUCH; want= ;;
*) fail "no mode '$mode': hello, heap, two, float, xmm, clock or stopped" ;;
esac
sh jig/aios build dragshare > "$t/build" 2>&1 || fail "the dragshare flavor does not build: $(grep -m1 'error' "$t/build" || tail -1 "$t/build")"
# shellcheck disable=SC2086
gcc -m32 -march=i486 -O2 -static -nostdlib -no-pie -fno-pie -fno-stack-protector -ffreestanding -Wl,--build-id=none -D$def -o "$t/probe" tests/programs/dragcalls.c || fail "the probe does not build"
first=
if [ "$mode" = two ]; then
	gcc -m32 -march=i486 -O2 -static -nostdlib -no-pie -fno-pie -fno-stack-protector -ffreestanding -Wl,--build-id=none -DFILL -o "$t/first" tests/programs/dragcalls.c || fail "the first probe does not build"
	first="first $t/first"
fi
if [ "$mode" = xmm ]; then
	gcc -m32 -march=i486 -O2 -static -nostdlib -no-pie -fno-pie -fno-stack-protector -ffreestanding -Wl,--build-id=none -DXMM -DPAT=0x11 -DSPIN=60 -o "$t/first" tests/programs/dragcalls.c || fail "the first probe does not build"
	first="first $t/first"
fi
# shellcheck disable=SC2086
ahead=; [ "$mode" = float ] && ahead="ahead $t/probe"
# shellcheck disable=SC2086
sh jig/aios pack "$t/arc.bin" $ahead stopwatch out/dragshare/stopwatch.bin $first probe "$t/probe" || fail "the archive was not made"
machine=$(sed -n 's/^machine *= *"MACHINE\.\(.*\)".*/\1/p' flavors/dragshare.toml)
timeout 12 sh "pool/MACHINE.$machine/machine.sh" out/dragshare/loader.elf "$t/arc.bin" < /dev/null 2> /dev/null | tr '\r' '\n' > "$t/got"
if [ "$mode" = stopped ]; then
	grep -q "touched address 4" "$t/got" && red "a Linux program wrote to address 4 and was not stopped"
	[ "$(grep -c "^Guru Meditation #0000000E\.00000004  program 2 stopped\$" "$t/got")" -eq 1 ] || red "the stopped program's Guru Meditation line is not there once, as the gate prints it: $(grep -v '^[0-9][0-9]:[0-9][0-9]$' "$t/got" | tr '\n' ' ' | cut -c1-160)"
	n=$(grep -c "Guru Meditation" "$t/got")
	[ "$n" -eq 1 ] || red "the console shows $n Guru Meditation lines where one program was stopped once: $(grep 'Guru Meditation' "$t/got" | tr '\n' ' ' | cut -c1-160)"
	other=$(grep -v -e '^[0-9][0-9]:[0-9][0-9]$' -e '^Guru Meditation ' -e '^$' "$t/got" | head -3 | tr '\n' ' ')
	[ -z "$other" ] || red "the kernel printed more than the Guru Meditation line: $(echo "$other" | cut -c1-160)"
	[ "$(grep -c '^00:0[1-9]$' "$t/got")" -ge 2 ] || red "the stopwatch did not go on after the program beside it was stopped"
	echo "stopped alone, one line, the stopwatch went on"; exit 0
fi
if [ "$mode" = two ]; then
	grep -q "Guru Meditation" "$t/got" && red "a program was stopped: $(grep -m1 'Guru Meditation' "$t/got")"
	said=$(sed -n 's/.*filled \([0-9][0-9]*\)$/\1/p' "$t/got" | tr '\n' ' ')
	# shellcheck disable=SC2086
	set -- $said
	[ $# -eq 2 ] || red "two programs should each say \"filled\" and a number; got: ${said:-nothing}"
	[ "$1" -gt 0 ] || red "the first program took nothing"
	[ "$1" = "$2" ] || red "the first program took $1 blocks and ended; the second, alone by then, got $2: it was left with the first one's count"
	echo "filled $1 and $2, each its own"; exit 0
fi
grep -q "Guru Meditation" "$t/got" && red "a program was stopped: $(grep -m1 "Guru Meditation" "$t/got")"
if [ "$mode" = xmm ]; then
	lost=$(grep -m1 -o 'xmm lost: register [0-9]*' "$t/got")
	[ -z "$lost" ] || red "a program found another's numbers in its registers after one ended: $lost"
	[ "$(grep -c 'xmm kept$' "$t/got")" -eq 2 ] || red "two programs should each print \"xmm kept\": $(grep -v '^[0-9][0-9]:[0-9][0-9]$' "$t/got" | tr '\n' ' ' | cut -c1-120)"
fi
if [ "$mode" = clock ]; then
	wrong=$(grep -A2 'clock shape wrong' "$t/got" | sed 's/^[0-9][0-9]:[0-9][0-9]//' | grep -e 'clock shape wrong' -e '^nanoseconds' | tr '\n' ' ' | cut -c1-200)
	[ -z "$wrong" ] || red "$wrong"
fi
if [ "$mode" = float ]; then
	n=$(grep -c "$want\$" "$t/got")
	[ "$n" -eq 2 ] || red "the first program in the archive and the last should each print \"$want\"; $n did: $(grep -v '^[0-9][0-9]:[0-9][0-9]$' "$t/got" | tr '\n' ' ' | cut -c1-120)"
fi
# the line may follow the stopwatch's on the shared console: it redraws its own in place and never ends it
grep -q "$want\$" "$t/got" || red "the Linux program never printed \"$want\": $(tr '\n' ' ' < "$t/got" | cut -c1-120)"
[ "$(grep -c '^00:0[1-9]$' "$t/got")" -ge 2 ] || red "the stopwatch did not tick two seconds beside it: $(tr '\n' ' ' < "$t/got" | cut -c1-120)"
echo "$want, beside the stopwatch"
