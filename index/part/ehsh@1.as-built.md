# PART.ehsh@1 as built

Hand-derived from pool/PART.ehsh@1/src/main.rs on 2026-12-22 (the generator is
plan 7.1).  AiOs's own shell, written for AiOs in Rust (tenet 11) from nothing,
after the design of xv6's sh (MIT, read a line, cut it into words, run it); no
line of xv6 or of bash is in it.  304 lines, 247 of them not comments or blank.

## What it does
Reads standard input one byte at a time into a line of up to 1,024 bytes; a
newline or the end of input ends the line, and each line is run before the next
is read.  A line is cut into commands at each `;` outside quotes, and each command
into words at blanks (space, tab) outside quotes; up to 64 words.  Inside single
quotes every byte is kept as it is.  Inside double quotes a backslash keeps the
next byte only if it is `"`, `\`, `$` or a backtick, and is kept itself before
anything else (bash's rule).  Outside quotes a backslash keeps the next byte,
whatever it is.  Words past 64 and bytes past 1,024 are dropped.

Two commands: `echo` writes its words with one blank between each and a newline;
`exit N` stops ehSh at once with N's low 8 bits (decimal digits up to the first that
is not one), or with the last command's status if no N.  Anything else writes
`ehsh: NAME: command not found` to standard error and sets the status to 127.  At
the end of input ehSh stops with the last status.  No variables, no `$`, no globbing,
no redirection, no pipes, and no other program is ever run: AiOs cannot start one
from another yet.

## What it asks of the system
Three Linux system calls over `int 0x80`, and nothing else: read (3) on fd 0,
one byte at a time; write (4) on fd 1 and fd 2; exit (1).  No C library: ehSh
writes its own memset and memcpy, the two routines Rust's compiler calls by
itself to fill and copy arrays.  No memory beyond its stack and its file: the
kernel it runs on (PART.loader@10) hands out memory to any program, and ehSh takes
none (SPEC.ehsh.4@1, findings 0088 item 6).

## How it is built
By the builder (jig/aios, rust_program): cargo, offline and locked, inside
pool/PART.ehsh@1/ so rust-toolchain.toml pins Rust 1.97.0, for the target
i586-unknown-linux-musl, with Rust's core and compiler_builtins compiled from
Rust's own source in the same build (-Zbuild-std; RUSTC_BOOTSTRAP=1 says it is
an unstable feature).  i586, not i686, because i686's core uses SSE2 for its
floating point (findings 0088 item 2).  Linked static, no start files, no
libraries, entered at `_start`, build id off, unused sections dropped; panics
abort.  14,356 bytes: 3,329 of code (.text), 4,800 of constants (.rodata; most
are file names for panic messages, which include the paths of the build host's
Rust source), and the ELF headers; no .data, no .bss.  No SSE or MMX
instruction is in it.

## On AiOs
Run by PART.loader@10 and PART.gate@2 as a normal Linux program file, in ring 3,
on MACHINE.serial-only@1.  In Claude's workspace, under software emulation (not
the jig), typed the eleven lines of tests/fixtures/ehsh/echo.in it puts on the
console exactly what bash 3.2.57 wrote for them, then the kernel's `exit 0`;
`exit 3` and `exit 4` mid-line stop it as bash stops.
