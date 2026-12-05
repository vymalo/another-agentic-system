use std::path::PathBuf;

/// The audience the deployment's issuer is known by, unless the configuration says another.
pub const DEFAULT_AUDIENCE: &str = "another-idp";

/// Where the process gets its leaf (`leaf.source` of the configuration file).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum LeafConfig {
    /// No leaf: the process signs nothing, and its readiness depends on none. A local run.
    #[default]
    None,
    /// The deployment's issuer: a certificate request and the pod's projected service-account token (`leaf/v1`).
    Issuer {
        /// The issuer's in-cluster address, an absolute `http` or `https` URL.
        url: String,
        /// The issuer's name, the audience of the projected token.
        audience: String,
        /// Where the kubelet projects the token.
        token_path: PathBuf,
    },
    /// A chain and a key from files, for tests and for operators with their own tooling.
    Files {
        /// A PEM chain, leaf first.
        chain: PathBuf,
        /// The leaf's PKCS#8 key, PEM.
        key: PathBuf,
    },
}

impl LeafConfig {
    /// Whether the process holds a leaf of its own: the source is not `none`.
    #[must_use]
    pub fn is_set(&self) -> bool {
        !matches!(self, Self::None)
    }
}
