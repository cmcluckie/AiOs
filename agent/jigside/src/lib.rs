// SPDX-License-Identifier: GPL-2.0-only
//! jigside: what the mechanic and the tester both need of the jig and the repo, and
//! nothing of either's job (findings 0080): the judge, which runs tests on the jig
//! over ssh and reads their lines; the look, which answers from a copy of the repo;
//! the run records; and small helpers.  No prompt and no part plan is in here, so
//! the tester can share it without sharing anything of the mechanic's mind.

pub mod judge;
pub mod look;
pub mod record;
pub mod util;
