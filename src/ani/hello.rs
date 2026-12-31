// Return the next record boundary until the first handshake is complete.
pub fn needed(data: &[u8]) -> usize {
    let mut pos = 0;
    let mut header = Vec::with_capacity(4);
    let mut total = 0;
    while pos < 8192 {
        if data.len() < pos + 5 {
            return pos + 5;
        }
        if data[pos] != 22 || data[pos + 1] != 3 {
            return 0;
        }
        let len = u16::from_be_bytes([data[pos + 3], data[pos + 4]]) as usize;
        if len == 0 {
            return 0;
        }
        let end = pos + 5 + len;
        if data.len() < end {
            return end;
        }
        header.extend(data[pos + 5..end].iter().take(4 - header.len()));
        total += len;
        if header.len() == 4
            && (header[0] != 1
                || header[1] != 0
                || total >= 4 + u16::from_be_bytes([header[2], header[3]]) as usize)
        {
            return 0;
        }
        pos = end;
    }
    0
}
fn block<'a>(input: &mut &'a [u8], width: usize) -> Option<&'a [u8]> {
    let (prefix, rest) = input.split_at_checked(width)?;
    let size = prefix.iter().fold(0usize, |n, b| n * 256 + usize::from(*b));
    let (value, tail) = rest.split_at_checked(size)?;
    *input = tail;
    Some(value)
}
pub fn sni_offset(data: &[u8]) -> Option<usize> {
    let mut wire = data;
    let mut hs = Vec::new();
    while !wire.is_empty() {
        if wire.first() != Some(&22) || wire.get(1) != Some(&3) {
            return None;
        }
        wire = wire.get(3..)?;
        let record = block(&mut wire, 2)?;
        hs.extend_from_slice(record);
        if hs.len() >= 4
            && hs[1] == 0
            && hs.len() >= 4 + usize::from(u16::from_be_bytes([hs[2], hs[3]]))
        {
            break;
        }
    }
    if hs.first() != Some(&1) {
        return None;
    }
    let mut body = block(&mut hs.get(1..)?, 3)?.get(34..)?;
    block(&mut body, 1)?;
    block(&mut body, 2)?;
    block(&mut body, 1)?;
    let mut extensions = block(&mut body, 2)?;
    while !extensions.is_empty() {
        let (kind, rest) = extensions.split_at_checked(2)?;
        extensions = rest;
        let mut value = block(&mut extensions, 2)?;
        if kind != [0, 0] {
            continue;
        }
        let mut names = block(&mut value, 2)?;
        while let Some((&ty, rest)) = names.split_first() {
            names = rest;
            let name = block(&mut names, 2)?;
            if ty != 0 || name.is_empty() {
                continue;
            }
            let mut offset = name.as_ptr() as usize - hs.as_ptr() as usize;
            let mut records = data;
            while !records.is_empty() {
                records = records.get(3..)?;
                let payload = block(&mut records, 2)?;
                if offset < payload.len() {
                    return Some(data.len() - records.len() - payload.len() + offset);
                }
                offset -= payload.len();
            }
        }
    }
    None
}
#[cfg(target_os = "linux")]
mod linux {
    use std::{
        io,
        os::fd::AsRawFd,
        pin::Pin,
        task::{Context, Poll, ready},
    };
    use tokio::{
        io::{AsyncRead, AsyncWrite, Interest, ReadBuf},
        net::TcpStream,
    };
    fn send(socket: &TcpStream) -> io::Result<()> {
        // The borrowed socket and one-byte buffer remain live through send.
        let n = unsafe {
            libc::send(
                socket.as_raw_fd(),
                b"a".as_ptr().cast(),
                1,
                libc::MSG_OOB | libc::MSG_NOSIGNAL,
            )
        };
        match n {
            1 => Ok(()),
            -1 => Err(io::Error::last_os_error()),
            _ => Err(io::ErrorKind::WriteZero.into()),
        }
    }
    pub async fn urgent(socket: &TcpStream) -> io::Result<()> {
        socket.async_io(Interest::WRITABLE, || send(socket)).await
    }
    pub struct UrgentHello {
        socket: TcpStream,
        remaining: Option<usize>,
        started: bool,
        prefix: usize,
        delay: Option<Pin<Box<tokio::time::Sleep>>>,
    }
    impl UrgentHello {
        pub fn new(socket: TcpStream, early: bool) -> Self {
            Self {
                socket,
                remaining: None,
                started: false,
                prefix: if early { 6 } else { 0 },
                delay: None,
            }
        }
    }
    impl AsyncRead for UrgentHello {
        fn poll_read(
            mut self: Pin<&mut Self>,
            cx: &mut Context<'_>,
            buf: &mut ReadBuf<'_>,
        ) -> Poll<io::Result<()>> {
            Pin::new(&mut self.socket).poll_read(cx, buf)
        }
    }
    impl AsyncWrite for UrgentHello {
        fn poll_write(
            mut self: Pin<&mut Self>,
            cx: &mut Context<'_>,
            buf: &[u8],
        ) -> Poll<io::Result<usize>> {
            if buf.is_empty() {
                return Poll::Ready(Ok(0));
            }
            if !self.started {
                self.remaining = super::sni_offset(&buf[..buf.len().min(8192)]);
                self.started = true;
                if self.remaining.is_none() {
                    return Poll::Ready(Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "no complete SNI in initial TLS write",
                    )));
                }
            }
            if let Some(timer) = &mut self.delay {
                ready!(timer.as_mut().poll(cx));
                self.delay = None;
            }
            if let Some(left) = self.remaining {
                if left > 0 {
                    let limit = if self.prefix > 0 {
                        left.min(self.prefix)
                    } else {
                        left
                    };
                    let n = ready!(
                        Pin::new(&mut self.socket).poll_write(cx, &buf[..limit.min(buf.len())])
                    )?;
                    self.remaining = Some(left - n);
                    if self.prefix > 0 {
                        self.prefix -= n;
                        if self.prefix == 0 {
                            self.delay = Some(Box::pin(tokio::time::sleep(
                                std::time::Duration::from_millis(5),
                            )));
                        }
                    }
                    return Poll::Ready(Ok(n));
                }
                loop {
                    ready!(self.socket.poll_write_ready(cx))?;
                    match self
                        .socket
                        .try_io(Interest::WRITABLE, || send(&self.socket))
                    {
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => continue,
                        result => {
                            result?;
                            break;
                        }
                    }
                }
                self.remaining = None;
            }
            Pin::new(&mut self.socket).poll_write(cx, buf)
        }
        fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            Pin::new(&mut self.socket).poll_flush(cx)
        }
        fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            Pin::new(&mut self.socket).poll_shutdown(cx)
        }
    }
}
#[cfg(target_os = "linux")]
pub use linux::{UrgentHello, urgent};
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn across_records() {
        let mut hs = vec![1, 0, 0, 0];
        hs.extend([0; 34]);
        hs.extend([0, 0, 2, 19, 1, 1, 0, 0, 13, 0, 0, 0, 9, 0, 7, 0, 0, 4]);
        hs.extend(b"test");
        hs[3] = (hs.len() - 4) as u8;
        let mut wire = vec![22, 3, 1, 0, hs.len() as u8];
        wire.extend(&hs);
        wire.extend(b"tail");
        use super::super::{backend::Operation, manual};
        let (first, rest) = manual::split(&wire, Operation::SniRecord).unwrap();
        assert!(first.ends_with(b"t"));
        assert_eq!([&first[5..], &rest[5..]].concat(), wire[5..]);
        assert_eq!(rest[4], 3);
        let (first, rest) = manual::split(&wire, Operation::SniWrite).unwrap();
        assert!(first.ends_with(b"t"));
        assert_eq!([first, rest].concat(), wire);
        for cut in 1..hs.len() {
            let mut data = vec![];
            for part in [&hs[..cut], &hs[cut..]] {
                data.extend([22, 3, 1, 0, part.len() as u8]);
                data.extend(part)
            }
            assert_eq!(needed(&data), 0);
            assert_eq!(data[sni_offset(&data).unwrap()], b't');
            for i in 0..data.len() {
                assert!(sni_offset(&data[..i]).is_none())
            }
        }
    }
}
