// PART.ehsh@2: @1, copied unchanged for part 29; the 3090 makes it run other
// programs (SPEC.ehsh.5@1 to 7@1, agent/plans/ehsh-run.toml).  @1's header:
// PART.ehsh@1: ehSh, the AiOs shell.  Reads commands from standard input and runs
// the two it knows, echo and exit, the way bash 3.2.57 does (SPEC.ehsh.1@1,
// SPEC.ehsh.2@1).  Written for AiOs in Rust (tenet 11), with no standard library:
// it talks to the nucleus only through three Linux system calls, read, write and
// exit, over int 0x80.  The design is xv6's sh (MIT, 2006 on): read a line, cut
// it into words, run it; no line of xv6's is in here.
//
// SPDX-License-Identifier: GPL-2.0-only
#![cfg_attr(not(test), no_std)]
#![cfg_attr(not(test), no_main)]

/// The longest line ehSh reads, and the most words in one command.
const LINE_MAX: usize = 1024;
const WORDS_MAX: usize = 64;

/// One command, cut into words: each word is a run of bytes in `text`.
struct Command {
	text: [u8; LINE_MAX],
	len: usize,
	starts: [usize; WORDS_MAX],
	ends: [usize; WORDS_MAX],
	count: usize,
}

impl Command {
	fn new() -> Command {
		Command { text: [0; LINE_MAX], len: 0, starts: [0; WORDS_MAX], ends: [0; WORDS_MAX], count: 0 }
	}

	fn word(&self, i: usize) -> &[u8] {
		&self.text[self.starts[i]..self.ends[i]]
	}

	fn begin_word(&mut self) {
		if self.count < WORDS_MAX {
			self.starts[self.count] = self.len;
			self.ends[self.count] = self.len;
			self.count += 1;
		}
	}

	fn push(&mut self, b: u8) {
		if self.len < LINE_MAX && self.count > 0 {
			self.text[self.len] = b;
			self.len += 1;
			self.ends[self.count - 1] = self.len;
		}
	}

	fn clear(&mut self) {
		self.len = 0;
		self.count = 0;
	}
}

/// What the cutter is inside of, between one byte and the next.
#[derive(Clone, Copy, PartialEq)]
enum Quote {
	None,
	Single,
	Double,
}

/// Is this byte a blank, which ends a word outside quotes?
fn is_blank(b: u8) -> bool {
	b == b' ' || b == b'\t'
}

/// What the shell does after a command: carry on, or stop with a status.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Next {
	Go(i32),
	Stop(i32),
}

/// Runs every command in one line, in order, each ended by an unquoted `;` or
/// the end of the line.  Returns what the last one said.
fn run_line(line: &[u8], out: &mut dyn FnMut(&[u8]), mut status: i32) -> Next {
	let mut cmd = Command::new();
	let mut quote = Quote::None;
	let mut in_word = false;
	let mut i = 0;
	while i < line.len() {
		let b = line[i];
		i += 1;
		match quote {
			Quote::Single => {
				if b == b'\'' { quote = Quote::None } else { cmd.push(b) }
			}
			Quote::Double => {
				if b == b'"' {
					quote = Quote::None
				} else if b == b'\\' && i < line.len() && is_double_escape(line[i]) {
					cmd.push(line[i]);
					i += 1;
				} else {
					cmd.push(b)
				}
			}
			Quote::None => {
				if is_blank(b) {
					in_word = false;
					continue;
				}
				if b == b';' {
					match run_command(&cmd, out, status) {
						Next::Go(s) => status = s,
						stop => return stop,
					}
					cmd.clear();
					in_word = false;
					continue;
				}
				if !in_word {
					cmd.begin_word();
					in_word = true;
				}
				match b {
					b'\'' => quote = Quote::Single,
					b'"' => quote = Quote::Double,
					b'\\' if i < line.len() => {
						cmd.push(line[i]);
						i += 1;
					}
					_ => cmd.push(b),
				}
			}
		}
	}
	run_command(&cmd, out, status)
}

/// Inside double quotes a backslash only escapes these, as in bash.
fn is_double_escape(b: u8) -> bool {
	b == b'"' || b == b'\\' || b == b'$' || b == b'`'
}

/// Runs one command.  An empty one changes nothing.
fn run_command(cmd: &Command, out: &mut dyn FnMut(&[u8]), status: i32) -> Next {
	if cmd.count == 0 {
		return Next::Go(status);
	}
	match cmd.word(0) {
		b"echo" => Next::Go(echo(cmd, out)),
		b"exit" => Next::Stop(exit_status(cmd, status)),
		_ => Next::Go(not_found(cmd, out)),
	}
}

/// echo: the words after it, one blank between each, then a newline.
fn echo(cmd: &Command, out: &mut dyn FnMut(&[u8])) -> i32 {
	for i in 1..cmd.count {
		if i > 1 { out(b" ") }
		out(cmd.word(i));
	}
	out(b"\n");
	0
}

/// exit: the number given, or the last command's status if none.
fn exit_status(cmd: &Command, status: i32) -> i32 {
	if cmd.count < 2 {
		return status;
	}
	parse_number(cmd.word(1)) & 0xff
}

/// A decimal number, as exit reads it; anything else counts as what it read so far.
fn parse_number(w: &[u8]) -> i32 {
	let mut n: i32 = 0;
	for &b in w {
		if !b.is_ascii_digit() { break }
		n = n.wrapping_mul(10).wrapping_add((b - b'0') as i32);
	}
	n
}

/// A command ehSh does not know yet: said on standard error, status 127, as bash.
fn not_found(cmd: &Command, _out: &mut dyn FnMut(&[u8])) -> i32 {
	sys::write(2, b"ehsh: ");
	sys::write(2, cmd.word(0));
	sys::write(2, b": command not found\n");
	127
}

/// Reads standard input a line at a time and runs each, until exit or the end.
fn shell() -> i32 {
	let mut buf = [0u8; LINE_MAX];
	let mut len = 0;
	let mut status = 0;
	let mut out = |s: &[u8]| { sys::write(1, s); };
	loop {
		let mut byte = [0u8; 1];
		let got = sys::read(0, &mut byte);
		let end = got <= 0;
		if !end && byte[0] != b'\n' {
			if len < LINE_MAX { buf[len] = byte[0]; len += 1; }
			continue;
		}
		if !end || len > 0 {
			match run_line(&buf[..len], &mut out, status) {
				Next::Go(s) => status = s,
				Next::Stop(s) => return s,
			}
		}
		if end { return status }
		len = 0;
	}
}

/// The three system calls ehSh uses, and nothing else of the machine.
#[cfg(not(test))]
mod sys {
	use core::arch::asm;

	fn call3(n: usize, a: usize, b: usize, c: usize) -> isize {
		let r: isize;
		unsafe {
			asm!("push ebx", "mov ebx, {a}", "int 0x80", "pop ebx",
				a = in(reg) a, inout("eax") n => r, in("ecx") b, in("edx") c);
		}
		r
	}

	pub fn read(fd: usize, buf: &mut [u8]) -> isize {
		call3(3, fd, buf.as_mut_ptr() as usize, buf.len())
	}

	pub fn write(fd: usize, s: &[u8]) {
		call3(4, fd, s.as_ptr() as usize, s.len());
	}

	pub fn exit(code: i32) -> ! {
		call3(1, code as usize, 0, 0);
		loop {}
	}
}

/// For the tests on a PC: what ehSh would write to standard error, dropped.
#[cfg(test)]
mod sys {
	pub fn write(_fd: usize, _s: &[u8]) {}
	pub fn read(_fd: usize, _b: &mut [u8]) -> isize { 0 }
}

#[cfg(not(test))]
#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
	sys::exit(shell())
}

/// The two memory routines the Rust compiler calls on its own, to fill and
/// copy arrays.  Written here because ehSh links no C library.
#[cfg(not(test))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memset(dst: *mut u8, b: i32, n: usize) -> *mut u8 {
	let mut i = 0;
	while i < n {
		unsafe { core::ptr::write_volatile(dst.add(i), b as u8) };
		i += 1;
	}
	dst
}

#[cfg(not(test))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memcpy(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
	let mut i = 0;
	while i < n {
		unsafe { core::ptr::write_volatile(dst.add(i), core::ptr::read_volatile(src.add(i))) };
		i += 1;
	}
	dst
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
	sys::write(2, b"ehsh: panic\n");
	sys::exit(134)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn run(line: &str) -> (String, Next) {
		let mut got = Vec::new();
		let next = run_line(line.as_bytes(), &mut |s: &[u8]| got.extend_from_slice(s), 0);
		(String::from_utf8(got).unwrap(), next)
	}

	#[test] fn echo_one() { assert_eq!(run("echo hello").0, "hello\n") }
	#[test] fn blanks_collapse() { assert_eq!(run("echo hello   world").0, "hello world\n") }
	#[test] fn single_quotes() { assert_eq!(run("echo 'a  b'").0, "a  b\n") }
	#[test] fn double_quotes() { assert_eq!(run("echo \"x  y\"").0, "x  y\n") }
	#[test] fn bare_echo() { assert_eq!(run("echo").0, "\n") }
	#[test] fn semicolons() { assert_eq!(run("echo one;echo two ; echo three").0, "one\ntwo\nthree\n") }
	#[test] fn backslash() { assert_eq!(run("echo it\\'s").0, "it's\n") }
	#[test] fn mixed() { assert_eq!(run("echo \"it's\" 'say \"hi\"'").0, "it's say \"hi\"\n") }
	#[test] fn escaped_blanks() { assert_eq!(run("echo a\\ \\ b").0, "a  b\n") }
	#[test] fn exit_number() { assert_eq!(run("exit 3").1, Next::Stop(3)) }
	#[test] fn exit_stops_line() { assert_eq!(run("echo a; exit 4; echo b"), ("a\n".into(), Next::Stop(4))) }
}
