/* Probe for TST.gate.clock@1, TST.gate.munmap@1 and TST.gate.avx@1: a Linux
 * program file with no C library, asking for what Dave Plummer's sieve asks for
 * (findings 0039), one thing per build, chosen with -DCLOCK, -DMUNMAP or -DAVX.
 * Built static for 32-bit x86 at Linux's usual address.  Not a component; never
 * admitted.
 *   CLOCK   clock_gettime64(CLOCK_PROCESS_CPUTIME_ID), the call behind the
 *           sieve's clock(): its milliseconds, one line each time they pass the
 *           next half second, as tests/programs/msprobe.c prints the ms door's;
 *           "clock_gettime64 N" and stop if the call fails
 *   MUNMAP  64 KiB asked for with mmap2, written, and given back with munmap,
 *           20,000 times (1.25 GiB in all, on a 64 MiB machine), as each sieve
 *           pass does; "munmap 20000 rounds", or where mmap2 failed
 *   SHAPE   clock_gettime64's answer as Linux lays it out: two 64-bit numbers,
 *           seconds then nanoseconds, 16 bytes.  The 16 bytes are filled with a
 *           mark first, and read back as four 32-bit words for two seconds of
 *           the clock: the top halves must be 0, the nanoseconds under a
 *           thousand million and seen to change; "clock shape ok", or what was
 *           wrong
 *   FILL    takes 64 KiB blocks until mmap2 refuses, says "filled" and how many,
 *           and exits 0 with none given back: what it took was its own, and
 *           ends with it.  With -DLATE it first counts to 100 million, so a
 *           FILL started beside it is done and gone before it takes its first
 *   FLOAT   divides 1.0 by 3.0 in SSE, which is inexact: Linux starts a program
 *           with every SSE exception masked (MXCSR 0x1f80), so it is not
 *           stopped; "float ok" and the masks it read, or "float control
 *           word wrong" where the x87 one is not Linux's 0x037f
 *   XMM     fills xmm0 to xmm7 with its own pattern (-DPAT, one byte), counts
 *           (-DSPIN, millions), and looks again: "xmm kept", or "xmm lost"
 *           and the register; the registers are the program's own, whoever
 *           ran or ended in between
 *   TOUCH   writes to address 4, which no program may: the gate must stop it
 *   HELLO   "elf hello" and exit 0: nothing but a Linux program file started
 *           and its write and exit_group answered
 *   ORDER   64 KiB then 4 KiB taken, and given back in the order taken, as the
 *           sieve's calloc and free do each pass, 20,000 times on a 64 MiB
 *           machine; "order rounds 20000", or where mmap2 failed
 *   KEEP    two 64 KiB blocks taken, the first given back while the second is
 *           still in use, then two more taken: neither may land on the
 *           second, and what was written there must still be there; "keep ok",
 *           or what went wrong
 *   AVX     one SSE and one AVX instruction, each checked: "sse ok", "avx ok";
 *           SSE is on already (TST.gate.sse@1), AVX is not */
static long sys(long n, long a, long b, long c, long d, long e)
{
	long r;
	__asm__ volatile("pushl %%ebp; movl %7, %%ebp; int $0x80; popl %%ebp"
		: "=a"(r) : "0"(n), "b"(a), "c"(b), "d"(c), "S"(d), "D"(e), "g"(0L) : "memory");
	return r;
}
static void say(const char *s, long v, int with)
{
	char b[64];
	int n = 0, k = 0;
	unsigned long u = v < 0 ? (unsigned long)-v : (unsigned long)v;
	char d[12];

	while (*s)
		b[n++] = *s++;
	if (with) {
		if (n)
			b[n++] = ' ';
		if (v < 0)
			b[n++] = '-';
		do { d[k++] = (char)('0' + u % 10); u /= 10; } while (u);
		while (k)
			b[n++] = d[--k];
	}
	b[n++] = '\n';
	sys(4, 1, (long)b, n, 0, 0);
}
#define NR_EXIT_GROUP		252
#define NR_MMAP2		192
#define NR_MUNMAP		91
#define NR_CLOCK_GETTIME64	403
#define CLOCK_PROCESS_CPUTIME_ID 2
void _start(void)
{
#if defined(CLOCK)
	struct { long long sec; long long nsec; } ts;
	unsigned long next = 0, ms;
	long r;

	for (;;) {
		r = sys(NR_CLOCK_GETTIME64, CLOCK_PROCESS_CPUTIME_ID, (long)&ts, 0, 0, 0);
		if (r) {
			say("clock_gettime64", r, 1);
			break;
		}
		ms = (unsigned long)ts.sec * 1000 + (unsigned long)ts.nsec / 1000000;	/* 32-bit: no divide helper (findings 0032) */
		if (ms >= next) {
			say("", (long)ms, 1);
			next += 500;
		}
	}
#elif defined(MUNMAP)
	long i, p, r;

	for (i = 0; i < 20000; i++) {
		p = sys(NR_MMAP2, 0, 65536, 3, 0x22, -1);	/* PROT_READ|PROT_WRITE, MAP_PRIVATE|MAP_ANONYMOUS */
		if (p < 0 && p > -4096) {
			say("mmap2 failed at round", i, 1);
			say("mmap2", p, 1);
			sys(NR_EXIT_GROUP, 1, 0, 0, 0, 0);
		}
		((volatile unsigned char *)p)[65535] = 1;
		r = sys(NR_MUNMAP, p, 65536, 0, 0, 0);
		if (r) {
			say("munmap", r, 1);
			sys(NR_EXIT_GROUP, 1, 0, 0, 0, 0);
		}
	}
	say("munmap rounds", i, 1);
#elif defined(SHAPE)
	static unsigned int w[4];	/* seconds low, high; nanoseconds low, high */
	unsigned int first = 0, last = 0, changes = 0, began = 0;
	long r, n = 0;

	for (;;) {
		w[0] = w[1] = w[2] = w[3] = 0xaaaaaaaaU;
		r = sys(NR_CLOCK_GETTIME64, CLOCK_PROCESS_CPUTIME_ID, (long)w, 0, 0, 0);
		if (r) {
			say("clock_gettime64", r, 1);
			break;
		}
		if (w[1] != 0 || w[3] != 0 || w[2] >= 1000000000U) {
			say("clock shape wrong: seconds' top half", (long)w[1], 1);
			say("nanoseconds", (long)w[2], 1);
			say("nanoseconds' top half", (long)w[3], 1);
			break;
		}
		if (!n++) {
			first = w[0];
			began = w[2];
		} else if (w[2] != last)
			changes++;
		last = w[2];
		if (w[0] >= first + 2) {
			if (changes < 100)
				say("clock shape wrong: the nanoseconds changed only this many times in two seconds", (long)changes, 1);
			else
				say("clock shape ok", 0, 0);
			break;
		}
	}
	(void)began;
#elif defined(FILL)
	long a, n = 0;
#ifdef LATE
	volatile long w;

	for (w = 0; w < 100000000; w++)
		;
#endif
	for (;;) {
		a = sys(NR_MMAP2, 0, 65536, 3, 0x22, -1);
		if (a < 0 && a > -4096)
			break;
		n++;
	}
	say("filled", n, 1);
#elif defined(FLOAT)
	static unsigned int one = 0x3f800000, three = 0x40400000, got;	/* 1.0 and 3.0 as the bits of a float */
	unsigned int mx = 0;
	unsigned short cw = 0;

	__asm__ volatile("stmxcsr %0" : "=m"(mx));
	__asm__ volatile("fnstcw %0" : "=m"(cw));
	__asm__ volatile("movss %1, %%xmm0; divss %2, %%xmm0; movss %%xmm0, %0"
		: "=m"(got) : "m"(one), "m"(three) : "memory");
	if ((mx & 0x1f80) != 0x1f80)
		say("float masks wrong", (long)mx, 1);
	else if (cw != 0x037f)
		say("float control word wrong", (long)cw, 1);
	else
		say(got == 0x3eaaaaab ? "float ok" : "float wrong", (long)mx, 1);
#elif defined(XMM)
	static unsigned char in[8][16] __attribute__((aligned(16))), out[8][16] __attribute__((aligned(16)));
	volatile long w;
	int r, k, bad = -1;

	for (r = 0; r < 8; r++)
		for (k = 0; k < 16; k++)
			in[r][k] = (unsigned char)(PAT + r * 16 + k);
	__asm__ volatile("movdqa (%0), %%xmm0; movdqa 16(%0), %%xmm1; movdqa 32(%0), %%xmm2; movdqa 48(%0), %%xmm3;"
		"movdqa 64(%0), %%xmm4; movdqa 80(%0), %%xmm5; movdqa 96(%0), %%xmm6; movdqa 112(%0), %%xmm7"
		: : "r"(in) : "memory");
	for (w = 0; w < SPIN * 1000000L; w++)
		;
	__asm__ volatile("movdqa %%xmm0, (%0); movdqa %%xmm1, 16(%0); movdqa %%xmm2, 32(%0); movdqa %%xmm3, 48(%0);"
		"movdqa %%xmm4, 64(%0); movdqa %%xmm5, 80(%0); movdqa %%xmm6, 96(%0); movdqa %%xmm7, 112(%0)"
		: : "r"(out) : "memory");
	for (r = 7; r >= 0; r--)
		for (k = 0; k < 16; k++)
			if (out[r][k] != in[r][k])
				bad = r;
	if (bad < 0)
		say("xmm kept", 0, 0);
	else
		say("xmm lost: register", bad, 1);
#elif defined(TOUCH)
	*(volatile int *)4 = 1;
	say("touched address 4 and went on", 0, 0);
#elif defined(HELLO)
	say("elf hello", 0, 0);
#elif defined(ORDER)
	long i, a, b;

	for (i = 0; i < 20000; i++) {
		a = sys(NR_MMAP2, 0, 65536, 3, 0x22, -1);
		b = sys(NR_MMAP2, 0, 4096, 3, 0x22, -1);
		if ((a < 0 && a > -4096) || (b < 0 && b > -4096)) {
			say("mmap2 failed at round", i, 1);
			sys(NR_EXIT_GROUP, 1, 0, 0, 0, 0);
		}
		((volatile unsigned char *)a)[65535] = 1;
		((volatile unsigned char *)b)[4095] = 1;
		if (sys(NR_MUNMAP, a, 65536, 0, 0, 0) || sys(NR_MUNMAP, b, 4096, 0, 0, 0)) {
			say("munmap failed at round", i, 1);
			sys(NR_EXIT_GROUP, 1, 0, 0, 0, 0);
		}
	}
	say("order rounds", i, 1);
#elif defined(KEEP)
	long a, b, c, d;
	volatile unsigned char *kept;

	a = sys(NR_MMAP2, 0, 65536, 3, 0x22, -1);
	b = sys(NR_MMAP2, 0, 65536, 3, 0x22, -1);
	if ((a < 0 && a > -4096) || (b < 0 && b > -4096)) {
		say("mmap2 failed", a < 0 && a > -4096 ? a : b, 1);
		sys(NR_EXIT_GROUP, 1, 0, 0, 0, 0);
	}
	kept = (volatile unsigned char *)b;
	kept[0] = 0x5a;
	kept[65535] = 0x5a;
	if (sys(NR_MUNMAP, a, 65536, 0, 0, 0)) {
		say("munmap of the first block failed", 0, 0);
		sys(NR_EXIT_GROUP, 1, 0, 0, 0, 0);
	}
	c = sys(NR_MMAP2, 0, 65536, 3, 0x22, -1);
	d = sys(NR_MMAP2, 0, 65536, 3, 0x22, -1);
	if ((c < 0 && c > -4096) || (d < 0 && d > -4096)) {
		say("mmap2 after munmap failed", c < 0 && c > -4096 ? c : d, 1);
		sys(NR_EXIT_GROUP, 1, 0, 0, 0, 0);
	}
	if ((unsigned long)c - (unsigned long)b < 65536 || (unsigned long)b - (unsigned long)c < 65536 ||
	    (unsigned long)d - (unsigned long)b < 65536 || (unsigned long)b - (unsigned long)d < 65536) {
		say("a block still in use was handed out again", 0, 0);
		sys(NR_EXIT_GROUP, 1, 0, 0, 0, 0);
	}
	((volatile unsigned char *)c)[0] = 0xa5;
	((volatile unsigned char *)d)[0] = 0xa5;
	say(kept[0] == 0x5a && kept[65535] == 0x5a ? "keep ok" : "keep overwritten", 0, 0);
#elif defined(AVX)
	static unsigned int a[8] __attribute__((aligned(32))) = { 1, 2, 3, 4, 5, 6, 7, 8 };
	static unsigned int b[8] __attribute__((aligned(32))) = { 10, 20, 30, 40, 50, 60, 70, 80 };
	static unsigned int c[8] __attribute__((aligned(32)));

	__asm__ volatile("movdqa %1, %%xmm0; paddd %2, %%xmm0; movdqa %%xmm0, %0"
		: "=m"(*(unsigned int (*)[4])c) : "m"(*(unsigned int (*)[4])a), "m"(*(unsigned int (*)[4])b) : "xmm0", "memory");
	say(c[0] == 11 && c[3] == 44 ? "sse ok" : "sse wrong", 0, 0);
	__asm__ volatile("vmovdqa %1, %%ymm1; vaddps %2, %%ymm1, %%ymm1; vmovdqa %%ymm1, %0"
		: "=m"(*(unsigned int (*)[8])c) : "m"(*(unsigned int (*)[8])a), "m"(*(unsigned int (*)[8])b) : "xmm1", "memory");
	say(c[7] != 0 ? "avx ok" : "avx wrong", 0, 0);
#endif
	sys(NR_EXIT_GROUP, 0, 0, 0, 0, 0);
	for (;;)
		;
}
