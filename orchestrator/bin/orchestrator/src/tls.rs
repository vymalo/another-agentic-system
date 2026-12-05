//! TLS for the agents' listener (ADR 0122): the thread tools over `https`, with a certificate the
//! deployment mounts (`server.agentListener.tls`). The certificate and key are read once, at
//! start. No client certificate is asked for: an agent proves itself with the grant's token.
//!
//! The listener is axum's [`Listener`] over a [`TcpListener`]: each accepted connection is
//! handshaken in a task of its own, with a time limit, so a client that opens a socket and says
//! nothing delays no one else. Only a finished handshake reaches the server.

use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::serve::Listener;
use rustls::ServerConfig;
use rustls::crypto::aws_lc_rs;
use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::server::TlsStream;

use crate::config::AgentTlsFiles;

/// How long a client has to finish the handshake.
const HANDSHAKE: Duration = Duration::from_secs(10);

/// Handshakes that finished and wait for the server to take them.
const BACKLOG: usize = 64;

/// The certificate and key could not be used. The text names the file and what is wrong with it.
#[derive(Debug, thiserror::Error)]
pub(crate) enum TlsError {
    /// A file could not be read or holds no PEM of the kind asked for.
    #[error("server.agentListener.tls.{key} ({path}): {reason}")]
    File {
        key: &'static str,
        path: String,
        reason: String,
    },
    /// The chain and the key were read but do not make a server certificate.
    #[error("server.agentListener.tls: the certificate and the key do not fit: {0}")]
    Config(rustls::Error),
}

/// Reads the files and builds the acceptor. HTTP/1.1 only: the thread tools' clients speak it, and
/// an `h2` negotiation would need the connection builder to follow.
///
/// # Errors
/// [`TlsError`] when a file cannot be read, holds no certificate or no key, or the two do not fit.
pub(crate) fn acceptor(files: &AgentTlsFiles) -> Result<TlsAcceptor, TlsError> {
    let chain = CertificateDer::pem_file_iter(&files.cert_file)
        .and_then(|certs| certs.collect::<Result<Vec<_>, _>>())
        .map_err(|e| TlsError::File {
            key: "certFile",
            path: files.cert_file.clone(),
            reason: e.to_string(),
        })?;
    if chain.is_empty() {
        return Err(TlsError::File {
            key: "certFile",
            path: files.cert_file.clone(),
            reason: "no certificate in the file".to_owned(),
        });
    }
    let key = PrivateKeyDer::from_pem_file(&files.key_file).map_err(|e| TlsError::File {
        key: "keyFile",
        path: files.key_file.clone(),
        reason: e.to_string(),
    })?;
    let mut config = ServerConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(TlsError::Config)?
        .with_no_client_auth()
        .with_single_cert(chain, key)
        .map_err(TlsError::Config)?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(TlsAcceptor::from(Arc::new(config)))
}

/// A [`TcpListener`] that hands the server TLS streams.
pub(crate) struct TlsListener {
    local: SocketAddr,
    ready: mpsc::Receiver<(TlsStream<TcpStream>, SocketAddr)>,
    accepting: JoinHandle<()>,
}

impl TlsListener {
    /// Starts accepting on `tcp`; every connection is handshaken with `acceptor`.
    ///
    /// # Errors
    /// The listener's address cannot be read.
    pub(crate) fn new(tcp: TcpListener, acceptor: TlsAcceptor) -> io::Result<Self> {
        let local = tcp.local_addr()?;
        let (tx, ready) = mpsc::channel(BACKLOG);
        let accepting = tokio::spawn(accept_loop(tcp, acceptor, tx));
        Ok(Self {
            local,
            ready,
            accepting,
        })
    }
}

impl Drop for TlsListener {
    fn drop(&mut self) {
        self.accepting.abort();
    }
}

async fn accept_loop(
    tcp: TcpListener,
    acceptor: TlsAcceptor,
    ready: mpsc::Sender<(TlsStream<TcpStream>, SocketAddr)>,
) {
    loop {
        let (stream, peer) = match tcp.accept().await {
            Ok(accepted) => accepted,
            Err(e) => {
                // A descriptor limit or a connection reset before accept: wait and go on.
                tracing::warn!(error = %e, "the agents' listener could not accept a connection");
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        let acceptor = acceptor.clone();
        let ready = ready.clone();
        tokio::spawn(async move {
            match tokio::time::timeout(HANDSHAKE, acceptor.accept(stream)).await {
                Ok(Ok(tls)) => {
                    let _ = ready.send((tls, peer)).await;
                }
                Ok(Err(e)) => {
                    tracing::debug!(%peer, error = %e, "the agents' listener refused a TLS handshake");
                }
                Err(_) => {
                    tracing::debug!(%peer, "a TLS handshake on the agents' listener timed out");
                }
            }
        });
    }
}

impl Listener for TlsListener {
    type Io = TlsStream<TcpStream>;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        loop {
            if let Some(next) = self.ready.recv().await {
                return next;
            }
            // The accepting task ended (it only does when aborted); nothing more will come.
            std::future::pending::<()>().await;
        }
    }

    fn local_addr(&self) -> io::Result<Self::Addr> {
        Ok(self.local)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use axum::Router;
    use axum::routing::get;
    use tokio_util::sync::CancellationToken;

    struct Pki {
        dir: std::path::PathBuf,
        ca_pem: String,
    }

    impl Drop for Pki {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    /// A CA, and a certificate it signs for `localhost`, written to a scratch directory.
    fn pki() -> (Pki, AgentTlsFiles) {
        let ca_key = rcgen::KeyPair::generate().unwrap();
        let mut ca_params = rcgen::CertificateParams::new(Vec::new()).unwrap();
        ca_params.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        ca_params
            .distinguished_name
            .push(rcgen::DnType::CommonName, "test CA");
        let ca = ca_params.clone().self_signed(&ca_key).unwrap();
        let leaf_key = rcgen::KeyPair::generate().unwrap();
        let leaf = rcgen::CertificateParams::new(vec!["localhost".to_owned()])
            .unwrap()
            .signed_by(&leaf_key, &rcgen::Issuer::new(ca_params, ca_key))
            .unwrap();
        let dir = std::env::temp_dir().join(format!("orch-tls-{}", uuid::Uuid::now_v7().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let cert_file = dir.join("tls.crt");
        let key_file = dir.join("tls.key");
        std::fs::write(&cert_file, leaf.pem()).unwrap();
        std::fs::write(&key_file, leaf_key.serialize_pem()).unwrap();
        (
            Pki {
                dir,
                ca_pem: ca.pem(),
            },
            AgentTlsFiles {
                cert_file: cert_file.display().to_string(),
                key_file: key_file.display().to_string(),
            },
        )
    }

    #[tokio::test]
    async fn serves_https_to_a_client_that_trusts_the_ca_and_refuses_one_that_does_not() {
        let (pki, files) = pki();
        let tcp = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = tcp.local_addr().unwrap().port();
        let listener = TlsListener::new(tcp, acceptor(&files).unwrap()).unwrap();
        let stop = CancellationToken::new();
        let served = tokio::spawn({
            let stop = stop.clone();
            async move {
                axum::serve(
                    listener,
                    Router::new().route("/ping", get(|| async { "pong" })),
                )
                .with_graceful_shutdown(stop.cancelled_owned())
                .await
            }
        });

        let url = format!("https://localhost:{port}/ping");
        let trusting = reqwest::Client::builder()
            .tls_certs_only([reqwest::Certificate::from_pem(pki.ca_pem.as_bytes()).unwrap()])
            .resolve("localhost", ([127, 0, 0, 1], port).into())
            .build()
            .unwrap();
        assert_eq!(
            trusting
                .get(&url)
                .send()
                .await
                .unwrap()
                .text()
                .await
                .unwrap(),
            "pong"
        );

        // Plain http to the TLS port and a client without the CA are both refused, and the
        // listener keeps serving afterwards.
        let plain = reqwest::get(format!("http://127.0.0.1:{port}/ping")).await;
        assert!(plain.is_err());
        let strangers = reqwest::Client::builder()
            .resolve("localhost", ([127, 0, 0, 1], port).into())
            .build()
            .unwrap();
        assert!(strangers.get(&url).send().await.is_err());
        assert_eq!(
            trusting
                .get(&url)
                .send()
                .await
                .unwrap()
                .text()
                .await
                .unwrap(),
            "pong"
        );

        stop.cancel();
        tokio::time::timeout(Duration::from_secs(5), served)
            .await
            .expect("the server drains")
            .unwrap()
            .unwrap();
    }

    #[test]
    fn a_missing_file_names_its_key_and_path() {
        let files = AgentTlsFiles {
            cert_file: "/nonexistent/tls.crt".to_owned(),
            key_file: "/nonexistent/tls.key".to_owned(),
        };
        let text = acceptor(&files).err().unwrap().to_string();
        assert!(text.contains("server.agentListener.tls.certFile"), "{text}");
        assert!(text.contains("/nonexistent/tls.crt"), "{text}");
    }

    #[test]
    fn a_certificate_file_with_no_certificate_is_refused() {
        let (pki, mut files) = pki();
        let empty = pki.dir.join("empty.crt");
        std::fs::write(&empty, "").unwrap();
        files.cert_file = empty.display().to_string();
        let text = acceptor(&files).err().unwrap().to_string();
        assert!(text.contains("no certificate"), "{text}");
    }
}
