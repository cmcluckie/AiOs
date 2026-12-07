// SPDX-License-Identifier: GPL-2.0-only
//! tester: the tester agent's program (design.md, agent 1: manufacture failures
//! before the world does), apart from the mechanic's (findings 0080).  It shares
//! the runtime and jigside with the mechanic, which know how to call a model and
//! how to run a test on the jig; it shares no prompt, no part plan and no code of
//! the mechanic's own.
//!
//!   tester break JOB
//!       one breaker on one green test of one part, its break judged on the jig
//!       (SPEC.agent.17)
//!   tester sweep FILE
//!       the breaker down a list of tests, a tally written as it goes, a break its
//!       own test missed given the whole suite (SPEC.tester.3)
//!
//! Exit 0 done, 1 no verdict, 2 asked wrongly or cannot run here.

mod brk;
mod sweep;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match (args.first().map(String::as_str), args.len()) {
        (Some("break"), 2) => brk::run(&args[1]),
        (Some("sweep"), 2) => sweep::run(&args[1]),
        _ => {
            eprintln!("tester: break JOB, or sweep FILE");
            2
        }
    };
    std::process::exit(code);
}
