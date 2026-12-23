//! The one wait of the scenarios: asking for a thread until it is what was waited for.

use std::time::{Duration, Instant};

use anyhow::Result;

use super::jqr;
use super::rpc::{Arg, Reply, Rpc};

/// When a wait gives up.
#[derive(Clone, Copy)]
pub(super) enum Limit {
    /// After `looks` looks. A stack that does not answer (HTTP 000) would take as many calls of
    /// `RPC_TIMEOUT` each, so the wait then ends once `silent_after` has passed.
    Looks { looks: u64, silent_after: Duration },
    /// At a time, whatever answered.
    Until(Instant),
}

/// Asks `getThread` every `every` until `reached` says so or `limit` is past. Gives the last
/// answer, and whether it was reached.
pub(super) fn for_thread(
    rpc: &Rpc,
    thread: &str,
    every: Duration,
    limit: Limit,
    mut reached: impl FnMut(&Reply) -> Result<bool>,
) -> Result<(bool, Reply)> {
    let started = Instant::now();
    let mut looks = 0;
    loop {
        let reply = rpc.call("getThread", &[Arg::Text("threadId", thread)])?;
        if reached(&reply)? {
            return Ok((true, reply));
        }
        looks += 1;
        let over = match limit {
            Limit::Looks {
                looks: most,
                silent_after,
            } => looks >= most || (reply.status == "000" && started.elapsed() >= silent_after),
            Limit::Until(deadline) => Instant::now() >= deadline,
        };
        if over {
            return Ok((false, reply));
        }
        std::thread::sleep(every);
    }
}

/// Asks every `every` whether the thread's state is `want`, at most `looks` times (the
/// `wait_state THREAD STATE` of a script). A silent stack ends it after `silent_after`.
pub(super) fn for_state(
    rpc: &Rpc,
    thread: &str,
    want: &str,
    every: Duration,
    looks: u64,
    silent_after: Duration,
) -> Result<bool> {
    let limit = Limit::Looks {
        looks,
        silent_after,
    };
    let (reached, _) = for_thread(rpc, thread, every, limit, |reply| {
        Ok(jqr(".state // empty", &reply.body)? == want)
    })?;
    Ok(reached)
}

#[cfg(test)]
mod tests {
    use super::super::Env;
    use super::super::testing::{answering, silent};
    use super::*;

    const EVERY: Duration = Duration::from_millis(10);

    fn rpc(base: &str) -> Result<Rpc> {
        Rpc::new(&Env::of(&[("RPC_TIMEOUT", "1")]), base, "x: y".into())
    }

    #[test]
    fn a_silent_stack_ends_the_wait_at_its_time_limit() -> Result<()> {
        let limit = Limit::Looks {
            looks: 100,
            silent_after: Duration::from_secs(2),
        };
        let started = Instant::now();
        let (reached, reply) = for_thread(&rpc(&silent()?)?, "t", EVERY, limit, |_| Ok(false))?;
        assert!(!reached);
        assert_eq!(reply.status, "000");
        assert!(
            started.elapsed() < Duration::from_secs(6),
            "{:?}",
            started.elapsed()
        );
        Ok(())
    }

    #[test]
    fn a_state_that_never_comes_ends_at_the_looks() -> Result<()> {
        let base = answering(|_, _| (200, r#"{"state":"working"}"#.into()))?;
        let rpc = rpc(&base)?;
        assert!(for_state(&rpc, "t", "working", EVERY, 1, Duration::ZERO)?);
        assert!(!for_state(&rpc, "t", "done", EVERY, 3, Duration::ZERO)?);
        Ok(())
    }

    #[test]
    fn a_stack_that_answers_keeps_every_look() -> Result<()> {
        let base = answering(|_, _| (200, "{}".into()))?;
        let limit = Limit::Looks {
            looks: 3,
            silent_after: Duration::ZERO,
        };
        let mut seen = 0;
        let (reached, _) = for_thread(&rpc(&base)?, "t", EVERY, limit, |_| {
            seen += 1;
            Ok(false)
        })?;
        assert!(!reached);
        assert_eq!(seen, 3);
        Ok(())
    }
}
