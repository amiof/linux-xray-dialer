// Manual, process-scoped Linux strategies. Never change a saved profile.
use super::{backend::Operation, hello};
use std::{
    io,
    pin::Pin,
    task::{Context, Poll, ready},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::TcpStream,
    time::Sleep,
};

pub(super) fn record_size() -> Option<usize> {
    std::env::var("ANI_METHOD")
        .ok()?
        .strip_prefix("multi-record:")?
        .parse()
        .ok()
        .filter(|n| (1..=4096).contains(n))
}

pub fn selected() -> anyhow::Result<Option<Operation>> {
    let Some(value) = std::env::var_os("ANI_METHOD") else {
        return Ok(None);
    };
    anyhow::ensure!(cfg!(target_os = "linux"), "ANI_METHOD requires Linux");
    Ok(Some(match value.to_str() {
        Some(_) if record_size().is_some() => Operation::MultiRecord,
        Some("sni-record") => Operation::SniRecord,
        Some("sni-write") => Operation::SniWrite,
        _ => anyhow::bail!(
            "invalid ANI_METHOD, expected sni-record, sni-write or multi-record:1..4096"
        ),
    }))
}
pub fn validate(p: &crate::Profile) -> anyhow::Result<()> {
    if selected()?.is_some() {
        anyhow::ensure!(
            !p.core_tls(),
            "ANI_METHOD unsupported with managed Xray TLS"
        );
        anyhow::ensure!(
            !p.fragment.enabled && p.mode == crate::config::Mode::Proxy,
            "ANI_METHOD requires proxy mode without Fragment"
        );
        let settings = super::settings::read(&crate::directory()?)?;
        anyhow::ensure!(
            settings.is_some_and(|s| s.recovery && !s.recovery_urgent),
            "ANI_METHOD requires recovery enabled and recovery_urgent disabled"
        );
    }
    Ok(())
}
pub(super) fn split(data: &[u8], op: Operation) -> Option<(Vec<u8>, Vec<u8>)> {
    let pos = hello::sni_offset(&data[..data.len().min(8192)])?;
    let end = 5 + usize::from(u16::from_be_bytes([data[3], data[4]]));
    let cut = pos + 1;
    if cut >= end
        || end > data.len()
        || pos < 7
        || u16::from_be_bytes([data[pos - 2], data[pos - 1]]) < 2
    {
        return None;
    }
    if op == Operation::SniWrite {
        return Some((data[..cut].to_vec(), data[cut..].to_vec()));
    }
    let mut first = data[..cut].to_vec();
    first[3..5].copy_from_slice(&((cut - 5) as u16).to_be_bytes());
    let mut tail = data[..3].to_vec();
    tail.extend_from_slice(&((end - cut) as u16).to_be_bytes());
    tail.extend_from_slice(&data[cut..]);
    Some((first, tail))
}

// Acknowledge only bytes owned by this buffer. Drain before any read or flush.
pub(super) struct Stream {
    tcp: TcpStream,
    method: Option<Operation>,
    pending: Vec<u8>,
    offset: usize,
    boundary: usize,
    early: bool,
    delay: Option<Pin<Box<Sleep>>>,
}
impl Stream {
    pub fn new(tcp: TcpStream, method: impl Into<Option<Operation>>) -> Self {
        Self {
            tcp,
            method: method.into(),
            pending: vec![],
            offset: 0,
            boundary: 0,
            early: false,
            delay: None,
        }
    }
    // Keep the shared DoH stream on its existing schedule.
    pub fn xray(tcp: TcpStream, method: Option<Operation>, early: bool) -> Self {
        Self {
            early,
            ..Self::new(tcp, method)
        }
    }
    fn drain(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        while self.offset < self.pending.len() {
            if let Some(timer) = &mut self.delay {
                ready!(timer.as_mut().poll(cx));
                self.delay = None
            }
            let end = if self.early && self.offset < 6 {
                6.min(self.pending.len())
            } else if self.offset < self.boundary {
                self.boundary
            } else {
                self.pending.len()
            };
            let n =
                ready!(Pin::new(&mut self.tcp).poll_write(cx, &self.pending[self.offset..end]))?;
            if n == 0 {
                return Poll::Ready(Err(io::ErrorKind::WriteZero.into()));
            }
            self.offset += n;
            if self.offset == self.boundary || (self.early && self.offset == 6) {
                self.delay = Some(Box::pin(tokio::time::sleep(Duration::from_millis(5))))
            }
        }
        self.pending.clear();
        if let Some(timer) = &mut self.delay {
            ready!(timer.as_mut().poll(cx));
            self.delay = None;
        }
        Poll::Ready(Ok(()))
    }
}
impl AsyncRead for Stream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        ready!(self.drain(cx))?;
        Pin::new(&mut self.tcp).poll_read(cx, buf)
    }
}
impl AsyncWrite for Stream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        ready!(self.drain(cx))?;
        if self.early
            && self.method.is_none()
            && self.offset == 0
            && buf.len() > 6
            && buf.starts_with(&[22, 3])
        {
            self.pending.extend_from_slice(&buf[..6]);
            return Poll::Ready(Ok(6));
        }
        if !buf.is_empty()
            && let Some(op) = self.method.take()
        {
            let n = buf.len().min(8192);
            if op == Operation::MultiRecord {
                let Some(mut wire) =
                    record_size().and_then(|size| super::direct::multi_record(&buf[..n], size))
                else {
                    return Poll::Ready(Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "multi-record requires a complete ClientHello",
                    )));
                };
                // Leave one original byte for the next write. OpenSSL must retry
                // writing until the transformed prefix has drained.
                wire.pop();
                self.pending = wire;

                return Poll::Ready(Ok(n - 1));
            }
            let Some((first, tail)) = split(&buf[..n], op) else {
                return Poll::Ready(Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "ANI_METHOD requires complete SNI in first TLS record",
                )));
            };
            self.boundary = first.len();
            let consumed = if op == Operation::SniRecord {
                first.len()
            } else {
                n - tail.len()
            };
            self.pending = first;
            crate::lab_event("sni_split");
            if op == Operation::SniRecord {
                self.pending.extend_from_slice(&tail[..5]);
            }
            return Poll::Ready(Ok(consumed));
        }
        Pin::new(&mut self.tcp).poll_write(cx, buf)
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        ready!(self.drain(cx))?;
        Pin::new(&mut self.tcp).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        ready!(self.drain(cx))?;
        Pin::new(&mut self.tcp).poll_shutdown(cx)
    }
}
