//! The deployment's model credentials for the broker's run routes (ADR 0084 decision 4): none.
//!
//! The orchestrator holds no model key and sends no bearer (ADR 0123). A model call carries the
//! person's signed prompt and the workload signature of the signer in front of it, so the broker
//! has nothing to lend: every lookup is `RunLeaseError::Unavailable`, which fails closed. A
//! composition detail of the binary: the broker sees only the `ModelCredentials` port.

use orch_ports::{ModelCredentials, RunLeaseError, ToolSecret};

/// The credentials of a deployment that has none: every model is unavailable.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoCredentials;

impl ModelCredentials for NoCredentials {
    async fn bearer(&self, model: &str) -> Result<Option<ToolSecret>, RunLeaseError> {
        Err(RunLeaseError::Unavailable(format!(
            "this orchestrator holds no credential for the model {model}"
        )))
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn no_model_has_a_credential_and_asking_fails_closed() {
        for model in ["model-a", "default", ""] {
            let error = NoCredentials.bearer(model).await.unwrap_err();
            assert!(matches!(&error, RunLeaseError::Unavailable(_)), "{error:?}");
        }
    }
}
