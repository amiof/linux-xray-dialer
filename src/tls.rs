use anyhow::{Result, ensure};
#[cfg(unix)]
use openssl::ssl::{SslConnector, SslMethod, SslVersion};
use serde::{Deserialize, Serialize};
use std::pin::Pin;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncWrite};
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
#[derive(Debug)]
pub struct Certificate;
impl std::fmt::Display for Certificate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TLS certificate validation failed")
    }
}
impl Connector {
    pub async fn connect(&self, name: &str, tcp: impl Stream + 'static) -> Result<Box<dyn Stream>> {
        match self {
            #[cfg(unix)]
            Self::Open(c) => {
                let mut s = SslStream::new(c.configure()?.into_ssl(name)?, tcp)?;
                if let Err(e) = Pin::new(&mut s).connect().await {
                    if s.ssl().verify_result() != openssl::x509::X509VerifyResult::OK {
                        return Err(anyhow::Error::new(e).context(Certificate));
                    }
                    return Err(e.into());
                }
                Ok(Box::new(s))
            }
            Self::Rust(c) => Ok(Box::new(
                c.connect(ServerName::try_from(name.to_owned())?, tcp)
                    .await
                    .map_err(|e| {
                        if matches!(
                            e.get_ref()
                                .and_then(|x| x.downcast_ref::<tokio_rustls::rustls::Error>()),
                            Some(tokio_rustls::rustls::Error::InvalidCertificate(_))
                        ) {
                            anyhow::Error::new(e).context(Certificate)
                        } else {
                            e.into()
                        }
                    })?,
            )),
        }
    }
}

use crate::config::Fragment;
use std::task::{Context, Poll};
use tokio::time::{Duration, Sleep, sleep};

// Split only the TLS client's initial write. TCP may coalesce writes on the wire.
pub struct FirstWrite<T> {
    inner: T,
    options: Fragment,
    remaining: Option<usize>,
    delay: Option<Pin<Box<Sleep>>>,
}
impl<T> FirstWrite<T> {
    pub fn new(inner: T, options: Fragment) -> Self {
        Self {
            inner,
            options,
            remaining: None,
            delay: None,
        }
    }
}
impl<T: AsyncRead + Unpin> AsyncRead for FirstWrite<T> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}
impl<T: AsyncWrite + Unpin> AsyncWrite for FirstWrite<T> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        let this = self.get_mut();
        if buf.is_empty() || this.remaining == Some(0) {
            return Pin::new(&mut this.inner).poll_write(cx, buf);
        }
        if let Some(delay) = &mut this.delay {
            std::task::ready!(delay.as_mut().poll(cx));
            this.delay = None;
        }
        let left = this.remaining.get_or_insert(buf.len());
        let limit = buf.len().min(*left).min(this.options.size);
        let n = std::task::ready!(Pin::new(&mut this.inner).poll_write(cx, &buf[..limit]))?;
        *left -= n;
        if *left > 0 && n > 0 && this.options.interval_ms > 0 {
            this.delay = Some(Box::pin(sleep(Duration::from_millis(
                this.options.interval_ms,
            ))));
        }
        Poll::Ready(Ok(n))
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

#[tokio::test]
async fn fragments_only_initial_write() {
    use tokio::io::AsyncWriteExt;
    let mut stream = FirstWrite::new(
        Vec::new(),
        Fragment {
            enabled: true,
            size: 8,
            interval_ms: 1,
        },
    );
    assert_eq!(stream.write(b"abcdefghijk").await.unwrap(), 8);
    stream.write_all(b"ijk").await.unwrap();
    assert_eq!(stream.write(b"0123456789").await.unwrap(), 10);
    assert_eq!(stream.inner, b"abcdefghijk0123456789");
}
