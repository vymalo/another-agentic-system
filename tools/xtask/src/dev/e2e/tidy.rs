//! What a scenario leaves on the stack is put away however it ends: a process of xtask's own waits
//! for the scenario's death (`Cleaner`) and then does it, so that a Ctrl-C or a kill leaves no
//! credential, device or public link behind. The hidden command is `dev e2e-tidy <what> <args>`.

use std::any::Any;
use std::ffi::OsStr;
use std::io::Read;

use anyhow::{Result, bail};

use super::super::stack_isolation::Cleaner;
use super::Env;

/// Starts the process that tidies up; what is returned lets it run when it is dropped.
pub(super) type Watch = fn(&[&str]) -> Result<Box<dyn Any>>;

pub(super) fn watched(args: &[&str]) -> Result<Box<dyn Any>> {
    let mut all = vec![OsStr::new("e2e-tidy")];
    all.extend(args.iter().map(OsStr::new));
    Ok(Box::new(Cleaner::start(&all)?))
}

/// The body of that process. It reads the variables of the scenario, which it was started with.
pub(in super::super) fn tidy(args: &[String]) -> Result<()> {
    // Closed by the parent, or by its death.
    std::io::stdin().read_to_end(&mut Vec::new())?;
    let env = Env::process();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["user-tools-relay"] => super::user_tools_relay::tidy(&env),
        ["notify", stamp] => super::notify::tidy(&env, stamp),
        ["share", dir] => super::share::tidy(&env, std::path::Path::new(dir)),
        ["signup", dir] => super::signup::tidy(std::path::Path::new(dir)),
        ["provisioner"] => super::provisioner::tidy(&env),
        _ => bail!("nothing to tidy up after {args:?}"),
    }
}
