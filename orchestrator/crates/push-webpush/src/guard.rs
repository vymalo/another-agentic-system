//! The egress guard at the connection: the host's addresses are judged by
//! [`EgressPolicy::check_connection`] and the client is handed only the ones that pass, so the
//! address that was judged is the address connected to (ADR 0046, decision 5: no DNS rebinding).

use std::error::Error;
use std::net::{IpAddr, SocketAddr};

use orch_ports::EgressPolicy;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};

/// A name that resolved to an address the guard refuses.
#[derive(Debug)]
pub(crate) struct EgressDenied;

impl std::fmt::Display for EgressDenied {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the egress guard refused the address")
    }
}

impl Error for EgressDenied {}

pub(crate) struct GuardedResolver {
    policy: EgressPolicy,
}

impl GuardedResolver {
    pub(crate) fn new(policy: EgressPolicy) -> Self {
        GuardedResolver { policy }
    }
}

impl Resolve for GuardedResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let policy = self.policy.clone();
        let host = name.as_str().to_owned();
        Box::pin(async move {
            let lookup = tokio::net::lookup_host((host.as_str(), 0))
                .await
                .map_err(|e| Box::new(e) as Box<dyn Error + Send + Sync>)?;
            let ips: Vec<IpAddr> = lookup.map(|addr: SocketAddr| addr.ip()).collect();
            let checked = policy
                .check_connection(&host, &ips)
                .map_err(|_| Box::new(EgressDenied) as Box<dyn Error + Send + Sync>)?;
            let addrs: Addrs = Box::new(checked.into_vec().into_iter());
            Ok(addrs)
        })
    }
}

/// Whether `error`, or a cause of it, is a refusal of the guard.
pub(crate) fn is_egress_denied(error: &reqwest::Error) -> bool {
    let mut source: Option<&(dyn Error + 'static)> = Some(error);
    while let Some(current) = source {
        if current.is::<EgressDenied>() {
            return true;
        }
        source = current.source();
    }
    false
}
