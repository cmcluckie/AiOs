/* SPDX-License-Identifier: GPL-2.0-only
 *
 * Checker for TST.timer.noisy@1: lifted/PART.timer.tsc-pit@2/tsccal.c, built
 * unchanged for 32-bit x86, run as an ordinary program on the jig, with the
 * test playing the 8254 and the processor's counter.
 *
 * In a program, "in", "out" and (after prctl PR_SET_TSC) "rdtsc" are not
 * allowed, so each one stops with SIGSEGV.  The handler reads the instruction,
 * does what the hardware would (a counter that ticks at 2 GHz, an 8254 channel
 * 2 counting down at 1,193,182 Hz, both worked out from one clock the test
 * keeps) and steps past it.  Nothing is real time, so every run is the same.
 *
 * Two runs:
 *   calm     every read of the 8254 costs 850 ns, as on a plain PC.  The part
 *            must say 2,000,000 kHz, within 500 ppm.
 *   stalled  the same, except that one read, the one that first sees the 8254
 *            move, stalls for 200 us (a machine busy elsewhere).  The first
 *            two waits then cannot be trusted, and SPEC.timer.1@1 says the
 *            part reports 0.  It is the failure path the breaker changed in
 *            findings 0082, which no test reached: there the 8254 was there,
 *            and the reading was bad.
 * Exit 0 green, 1 red.
 */
#define _GNU_SOURCE
#include <signal.h>
#include <stdio.h>
#include <string.h>
#include <sys/prctl.h>
#include <ucontext.h>
#include "tsccal.h"

#define TSC_KHZ      2000000ull		/* the counter: 2 GHz */
#define PIT_HZ       1193182ull
#define COST_RDTSC   20ull		/* cycles */
#define COST_IO      1700ull		/* 850 ns at 2 GHz */
#define STALL        400000ull		/* 200 us at 2 GHz */

static unsigned long long now;		/* the counter, in cycles */
static unsigned long long pit_start;	/* when channel 2 was loaded */
static int pit_loaded, flip, stall_armed, stalled;
static unsigned long traps;

static unsigned pit_count(void)
{
	unsigned long long ticks = (now - pit_start) * PIT_HZ / (TSC_KHZ * 1000);
	return (unsigned)(0xffff - (ticks & 0xffff));
}

static unsigned char in_port(unsigned port)
{
	now += COST_IO;
	if (port != 0x42 || !pit_loaded)
		return 0xff;
	unsigned c = pit_count();
	if (flip ^= 1)
		return c & 0xff;		/* LSB first */
	if ((c >> 8) != 0xff && stall_armed && !stalled) {
		stalled = 1;			/* the read that first sees it move */
		now += STALL;
		c = pit_count();
	}
	return c >> 8;
}

static void out_port(unsigned port, unsigned char v)
{
	now += COST_IO;
	if (port == 0x43) { flip = 0; pit_loaded = 0; return; }
	if (port == 0x42 && (flip ^= 1) == 0 && v == 0xff) { pit_loaded = 1; pit_start = now; }
}

static void trap(int sig, siginfo_t *si, void *ctx)
{
	(void)sig; (void)si;
	greg_t *r = ((ucontext_t *)ctx)->uc_mcontext.gregs;
	unsigned char *ip = (unsigned char *)r[REG_EIP];
	traps++;
	if (ip[0] == 0x0f && ip[1] == 0x31) {			/* rdtsc */
		now += COST_RDTSC;
		r[REG_EAX] = (greg_t)(unsigned)now;
		r[REG_EDX] = (greg_t)(unsigned)(now >> 32);
		r[REG_EIP] += 2;
	} else if (ip[0] == 0xe4) {				/* in al, imm8 */
		r[REG_EAX] = (r[REG_EAX] & ~0xff) | in_port(ip[1]);
		r[REG_EIP] += 2;
	} else if (ip[0] == 0xec) {				/* in al, dx */
		r[REG_EAX] = (r[REG_EAX] & ~0xff) | in_port(r[REG_EDX] & 0xffff);
		r[REG_EIP] += 1;
	} else if (ip[0] == 0xe6) {				/* out imm8, al */
		out_port(ip[1], r[REG_EAX] & 0xff);
		r[REG_EIP] += 2;
	} else if (ip[0] == 0xee) {				/* out dx, al */
		out_port(r[REG_EDX] & 0xffff, r[REG_EAX] & 0xff);
		r[REG_EIP] += 1;
	} else {
		printf("the part ran an instruction the test does not play: %02x %02x\n", ip[0], ip[1]);
		fflush(stdout);
		_exit(1);
	}
}

int main(void)
{
	struct sigaction sa;
	memset(&sa, 0, sizeof sa);
	sa.sa_sigaction = trap;
	sa.sa_flags = SA_SIGINFO;
	if (sigaction(SIGSEGV, &sa, 0) || prctl(PR_SET_TSC, PR_TSC_SIGSEGV, 0, 0, 0)) {
		printf("cannot trap rdtsc here\n");
		return 2;
	}

	unsigned long calm = tsccal_khz();
	if (!traps) { printf("nothing trapped: the part did not run against the test's 8254\n"); return 1; }
	unsigned long lo = TSC_KHZ - TSC_KHZ / 2000, hi = TSC_KHZ + TSC_KHZ / 2000;
	if (calm < lo || calm > hi) {
		printf("calm: the part said %lu kHz; the counter ticks at %llu kHz\n", calm, TSC_KHZ);
		return 1;
	}

	stall_armed = 1;
	unsigned long noisy = tsccal_khz();
	if (!stalled) { printf("stalled: the stall never happened, so this run proves nothing\n"); return 1; }
	if (noisy != 0) {
		printf("stalled: one read of the 8254 took 200 us and the part said %lu kHz; a reading it cannot trust must be 0\n", noisy);
		return 1;
	}
	printf("calm: %lu kHz; stalled: 0, as it should be\n", calm);
	return 0;
}
