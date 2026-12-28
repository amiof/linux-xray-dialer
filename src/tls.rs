use anyhow::{Result, ensure};
#[cfg(unix)]
use openssl::ssl::{SslConnector, SslMethod, SslVersion};
use serde::{Deserialize, Serialize};
#[cfg(unix)]
use std::pin::Pin;
use std::sync::Arc;
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpStream,
};
#[cfg(unix)]
use tokio_openssl::SslStream;
use tokio_rustls::{
    TlsConnector,
    rustls::{ClientConfig, RootCertStore, pki_types::ServerName},
};

#[derive(Copy, Clone, Deserialize, Serialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Backend {
    Openssl,
    Rustls,
}
#[derive(Clone)]
pub enum Connector {
    #[cfg(unix)]
    Open(SslConnector),
    Rust(TlsConnector),
}
pub trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}
impl Backend {
    pub fn build(self) -> Result<Connector> {
        Ok(match self {
            #[cfg(unix)]
            Self::Openssl => {
                let mut b = SslConnector::builder(SslMethod::tls_client())?;
                b.set_min_proto_version(Some(SslVersion::TLS1_2))?;
                b.set_alpn_protos(b"\x08http/1.1")?;
                Connector::Open(b.build())
            }
            #[cfg(windows)]
            Self::Openssl => anyhow::bail!("use rustls on Windows"),
            Self::Rustls => {
                let mut roots = RootCertStore::empty();
                roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
                ensure!(!roots.is_empty(), "no CA certificates");
                #[allow(deprecated)] // Explicit ring provider for the classic TLS comparison.
                let mut config = ClientConfig::builder_with_provider(
                    tokio_rustls::rustls::crypto::ring::default_provider().into(),
                )
                .with_safe_default_protocol_versions()?
                .with_root_certificates(roots)
                .with_no_client_auth();
                config.alpn_protocols = vec![b"http/1.1".to_vec()];
                Connector::Rust(TlsConnector::from(Arc::new(config)))
            }
        })
    }
}
impl Connector {
    pub async fn connect(&self, name: &str, tcp: TcpStream) -> Result<Box<dyn Stream>> {
        match self {
            #[cfg(unix)]
            Self::Open(c) => {
                let mut s = SslStream::new(c.configure()?.into_ssl(name)?, tcp)?;
                Pin::new(&mut s).connect().await?;
                Ok(Box::new(s))
            }
            Self::Rust(c) => Ok(Box::new(
                c.connect(ServerName::try_from(name.to_owned())?, tcp)
                    .await?,
            )),
        }
    }
}
