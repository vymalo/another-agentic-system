use std::sync::Arc;

use adam_leaf::{Backoff, CallSigner, Files, Issuer, LeafError, LeafHolder, LeafSource};

use crate::LeafConfig;

/// The process's leaf: a holder that renews it and hands out signers. Cheap to clone; clones share the holder.
#[derive(Clone)]
pub struct Signing {
    holder: Arc<LeafHolder>,
}

impl std::fmt::Debug for Signing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Signing")
            .field("ready", &self.holder.ready())
            .finish()
    }
}

impl Signing {
    /// A signing over `holder`, which the caller keeps alive (spawns its `run`, or installs a leaf).
    #[must_use]
    pub fn new(holder: Arc<LeafHolder>) -> Self {
        Self { holder }
    }

    /// Make a holder and keep a leaf in it from `source` for as long as the runtime lives: the task asks at once, then
    /// at two thirds of each leaf's life. Must run inside a tokio runtime.
    #[must_use]
    pub fn with_source(source: Arc<dyn LeafSource>) -> Self {
        let holder = LeafHolder::new();
        tokio::spawn(Arc::clone(&holder).run(source, Backoff::default()));
        Self { holder }
    }

    /// The signing `config` names, started: `None` for `LeafConfig::None`. Must run inside a tokio runtime.
    ///
    /// # Errors
    /// [`LeafError`] when the source cannot be built (the HTTP client of the issuer).
    pub fn start(config: &LeafConfig) -> Result<Option<Self>, LeafError> {
        let source: Arc<dyn LeafSource> = match config {
            LeafConfig::None => return Ok(None),
            LeafConfig::Issuer {
                url,
                audience,
                token_path,
            } => Arc::new(Issuer::new(
                url.clone(),
                audience.clone(),
                token_path.clone(),
            )?),
            LeafConfig::Files { chain, key } => Arc::new(Files::new(chain.clone(), key.clone())),
        };
        Ok(Some(Self::with_source(source)))
    }

    /// The holder.
    #[must_use]
    pub fn holder(&self) -> &Arc<LeafHolder> {
        &self.holder
    }

    /// True while a leaf is held and has not ended: the readiness check.
    #[must_use]
    pub fn ready(&self) -> bool {
        self.holder.ready()
    }

    /// A signer over the current leaf.
    ///
    /// # Errors
    /// [`LeafError::NoLeaf`] before the first leaf, [`LeafError::Expired`] once it ended.
    pub fn signer(&self) -> Result<CallSigner, LeafError> {
        self.holder.signer()
    }
}
