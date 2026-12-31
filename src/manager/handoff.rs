// Linux launcher owns the reservation until the agent acknowledges commit.
use super::*;
use std::os::fd::{AsFd, OwnedFd};
use uuid::Uuid;

pub struct Launch {
    _guard: Remove,
    listener: UnixListener,
    _lock: fs::File,
    request: Uuid,
}
impl Launch {
    pub fn reserve(dir: &Path) -> Result<Self> {
        let mut lock = options()
            .create(true)
            .truncate(false)
            .open(dir.join("launch.lock"))?;
        lock.try_lock().context("Busy: launch reserved")?;
        let request = Uuid::new_v4();
        let path = dir.join(format!("s-{}", request.simple()));
        let listener = UnixListener::bind(&path)?;
        let guard = Remove::owned(path)?;
        lock.set_len(0)?;
        std::io::Write::write_all(&mut lock, request.as_bytes())?;
        Ok(Self {
            listener,
            _guard: guard,
            _lock: lock,
            request,
        })
    }
    pub async fn cancelled(&self) {
        tokio::select! {_=self.listener.accept()=>(),_=tokio::signal::ctrl_c()=>()}
    }
    pub async fn spawn(&self, mut command: Command) -> Result<()> {
        let (parent, peer) = std::os::unix::net::UnixStream::pair()?;
        parent.set_nonblocking(true)?;
        let mut parent = UnixStream::from_std(parent)?;
        command
            .arg("--handoff")
            .stdin(Stdio::from(OwnedFd::from(peer)));
        let mut child = command.spawn()?;
        drop(command);
        let id = child.id().context("missing agent")?;
        let mut challenge = Vec::from(*Uuid::new_v4().as_bytes());
        challenge.extend(self.request.as_bytes());
        challenge.extend(id.to_be_bytes());
        let ready = async {
            parent.write_all(&challenge).await?;
            verify(&mut parent, &challenge).await?;
            let len = parent.read_u16().await?;
            ensure!(len <= 1024, "invalid status");
            let mut status = vec![0; len as usize];
            parent.read_exact(&mut status).await?;
            Ok::<_, anyhow::Error>(String::from_utf8(status)?)
        };
        let result = tokio::select! {biased;
        _=self.cancelled()=>Err(anyhow::anyhow!("startup cancelled")),
        result=timeout(Duration::from_secs(22),ready)=>result.context("startup timed out").and_then(|v|v)
        };
        // After acknowledgement, release is the only command that lets the
        // agent continue independently. EOF before release rolls back.
        if let Ok(status) = &result
            && parent.write_u8(b'C').await.is_ok()
            && matches!(
                timeout(Duration::from_secs(4), parent.read_u8()).await,
                Ok(Ok(b'A'))
            )
            && parent.write_u8(b'R').await.is_ok()
        {
            print!("{status}");
            return Ok(());
        }
        drop(parent);
        child.wait().await.context("CleanupPending: agent reap")?;
        result?;
        bail!("agent exited before commit")
    }
}
async fn verify(s: &mut UnixStream, expected: &[u8]) -> Result<()> {
    let mut bytes = vec![0; expected.len()];
    s.read_exact(&mut bytes).await?;
    ensure!(bytes == expected, "stale handoff");
    Ok(())
}
pub async fn cancel(dir: &Path) -> Result<fs::File> {
    let path = dir.join("launch.lock");
    let lock = options().create(true).truncate(false).open(&path)?;
    if lock.try_lock().is_ok() {
        return Ok(lock);
    }
    let token = fs::read(&path)?;
    if let Ok(id) = Uuid::from_slice(&token) {
        let address = dir.join(format!("s-{}", id.simple()));
        if let Err(e) = UnixStream::connect(address).await
            && !matches!(
                e.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
            )
        {
            return Err(e.into());
        }
    }
    timeout(Duration::from_secs(4), async {
        while lock.try_lock().is_err() {
            ensure!(fs::read(&path)? == token, "Superseded");
            sleep(Duration::from_millis(20)).await
        }
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("CleanupPending: launching agent")??;
    ensure!(fs::read(&path)? == token, "Superseded");
    Ok(lock)
}
pub struct Agent {
    socket: UnixStream,
    challenge: [u8; 36],
}
impl Agent {
    pub async fn receive() -> Result<Self> {
        let fd = std::io::stdin().as_fd().try_clone_to_owned()?;
        // Keep just the owned duplicate. No later child may inherit this channel.
        use std::os::fd::AsRawFd;
        let null = fs::File::open("/dev/null")?;
        // SAFETY: private agent startup owns stdin before any reader starts.
        if unsafe { libc::dup2(null.as_raw_fd(), 0) } < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let socket = std::os::unix::net::UnixStream::from(fd);
        socket.set_nonblocking(true)?;
        let mut socket = UnixStream::from_std(socket)?;
        let mut challenge = [0; 36];
        socket.read_exact(&mut challenge).await?;
        ensure!(
            challenge[32..] == std::process::id().to_be_bytes(),
            "wrong agent"
        );
        Ok(Self { socket, challenge })
    }
    pub fn generation(&self) -> Uuid {
        Uuid::from_slice(&self.challenge[..16]).unwrap()
    }
    pub async fn commit(mut self, status: &str) -> Result<()> {
        self.socket.write_all(&self.challenge).await?;
        self.socket.write_u16(status.len().try_into()?).await?;
        self.socket.write_all(status.as_bytes()).await?;
        ensure!(self.socket.read_u8().await? == b'C', "cancelled");
        self.socket.write_u8(b'A').await?;
        ensure!(
            self.socket.read_u8().await? == b'R',
            "launcher disconnected before release"
        );
        Ok(())
    }
}
pub async fn cancelled(agent: &Option<Agent>) {
    if let Some(a) = agent {
        while a.socket.readable().await.is_ok() {
            match a.socket.try_read(&mut [0]) {
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
                _ => break,
            }
        }
    } else {
        std::future::pending::<()>().await
    }
}
#[tokio::test]
async fn reject_stale_and_cancel_on_disconnect() {
    let (mut a, mut b) = UnixStream::pair().unwrap();
    a.write_all(b"old").await.unwrap();
    assert!(verify(&mut b, b"new").await.is_err());
    drop(a);
    timeout(
        Duration::from_secs(1),
        cancelled(&Some(Agent {
            socket: b,
            challenge: [0; 36],
        })),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn handoff_requires_final_release() {
    for release in [false, true] {
        let (mut parent, socket) = UnixStream::pair().unwrap();
        let agent = Agent {
            socket,
            challenge: [3; 36],
        };
        let (_, result) = tokio::join!(
            async move {
                verify(&mut parent, &[3; 36]).await.unwrap();
                assert_eq!(parent.read_u16().await.unwrap(), 0);
                parent.write_u8(b'C').await.unwrap();
                assert_eq!(parent.read_u8().await.unwrap(), b'A');
                if release {
                    parent.write_u8(b'R').await.unwrap()
                }
            },
            agent.commit("")
        );
        assert_eq!(result.is_ok(), release);
    }
}
