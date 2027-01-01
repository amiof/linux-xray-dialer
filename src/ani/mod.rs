pub mod app_dns;
pub mod backend;
mod direct;
mod dns;
mod hello;
pub mod manual;
mod observation;
pub mod recovery;
mod store;
use anyhow::{Context, Result, ensure};
pub use direct::{probe, serve};
use serde::{Deserialize, Serialize};
use std::{
    io,
    net::{IpAddr, SocketAddr},
    path::PathBuf,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    net::TcpStream,
    time::{Instant, timeout},
};

mod settings;
use settings::Settings;
pub struct Engine {
    dir: PathBuf,
    settings: Settings,
    plan: backend::Plan,
    trial: tokio::sync::Mutex<()>,
    disk: Arc<tokio::sync::Semaphore>,
}
impl Engine {
    async fn load(profile: Option<&crate::Profile>) -> Result<Option<Arc<Self>>> {
        let (dir, settings) = tokio::task::spawn_blocking(|| -> Result<_> {
            let dir = crate::directory()?;
            let settings = settings::read(&dir)?;
            Ok((dir, settings))
        })
        .await??;
        let generation = backend::next_generation();
        let plan = match profile {
            Some(p) => {
                let plan = backend::Plan::xray(p, settings.as_ref(), generation)?;
                if !plan.recovery_requested() {
                    return Ok(None);
                }
                plan
            }
            None => {
                let Some(s) = &settings else { return Ok(None) };
                backend::Plan::direct(
                    s.direct.as_ref().context("direct mode disabled")?,
                    generation,
                )?
            }
        };
        Ok(Some(Arc::new(Self {
            dir,
            settings: settings.context("missing ani.json")?,
            plan,
            trial: Default::default(),
            disk: Arc::new(tokio::sync::Semaphore::new(1)),
        })))
    }
    pub async fn recovery(profile: &crate::Profile) -> Result<Option<Arc<Self>>> {
        Self::load(Some(profile)).await
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Stage {
    Dns,
    Tcp,
    Tls,
    Upgrade,
    Http,
    Transport,
    Relay,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Kind {
    Dns,
    Timeout,
    Reset,
    Handshake,
    Certificate,
    Negotiation,
    Upgrade,
    Rejected,
    NoData,
    Stalled,
    Unavailable,
    Offline,
    Unknown,
}
#[derive(Debug, Serialize)]
pub struct Failure {
    stage: Stage,
    kind: Kind,
    at: u64,
    retryable: bool,
    confidence: &'static str,
    next: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<u16>,
    #[serde(skip)]
    original: anyhow::Error,
}
impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
impl Failure {
    fn new(stage: Stage, kind: Kind, original: anyhow::Error) -> Self {
        use Kind::*;
        let next = match kind {
            Dns => "check resolver policy",
            Certificate => "check name, trust and clock",
            Rejected | Upgrade => "check HTTP status, path and authorization",
            Offline => "check local route",
            Unavailable => "check listener",
            Reset | Timeout => "check endpoint reachability",
            Handshake => "inspect TLS peer and ALPN",
            NoData | Stalled => "inspect application progress",
            _ => "inspect transport logs",
        };
        Self {
            stage,
            kind,
            at: now(),
            retryable: matches!(stage, Stage::Tcp | Stage::Tls) && matches!(kind, Reset | Timeout),
            confidence: if matches!(kind, Unknown | Negotiation | Handshake) {
                "low"
            } else {
                "high"
            },
            next,
            status: None,
            original,
        }
    }
    fn classify(stage: Stage, err: anyhow::Error) -> Self {
        use io::ErrorKind as E;
        let io = err.downcast_ref::<io::Error>();
        #[cfg(unix)]
        let io = io.or_else(|| {
            err.downcast_ref::<openssl::ssl::Error>()
                .and_then(|e| e.io_error())
        });
        let kind = if stage == Stage::Dns {
            Kind::Dns
        } else {
            match io.map(|e| e.kind()) {
                Some(E::ConnectionRefused) => Kind::Unavailable,
                Some(E::NetworkUnreachable | E::NetworkDown) => Kind::Offline,
                Some(E::TimedOut) => Kind::Timeout,
                Some(E::ConnectionReset) => Kind::Reset,
                _ if err.downcast_ref::<crate::tls::Certificate>().is_some() => Kind::Certificate,
                _ => match stage {
                    Stage::Tls => Kind::Handshake,
                    Stage::Upgrade => Kind::Upgrade,
                    Stage::Transport => Kind::Negotiation,
                    _ => Kind::Unknown,
                },
            }
        };
        Self::new(stage, kind, err)
    }
    pub fn report(self) -> anyhow::Error {
        eprintln!(
            "{}",
            serde_json::to_string(&self).expect("serializable diagnostic")
        );
        self.original.context(self.kind)
    }
}
type Attempt<T> = std::result::Result<T, Failure>;
async fn timed<T>(stage: Stage, f: impl Future<Output = Result<T>>) -> Attempt<T> {
    match timeout(Duration::from_secs(6), f).await {
        Ok(r) => r.map_err(|e| Failure::classify(stage, e)),
        Err(e) => Err(Failure::new(stage, Kind::Timeout, e.into())),
    }
}
async fn addresses(host: &str, port: u16) -> Attempt<Vec<SocketAddr>> {
    if let Ok(ip) = host.parse() {
        return Ok(vec![SocketAddr::new(ip, port)]);
    }
    // Hold the permit until NSS returns, even if the caller times out.
    static DNS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(32);
    timed(Stage::Dns, async {
        let permit = DNS.acquire().await?;
        let name = host.to_owned();
        let ips = tokio::task::spawn_blocking(move || {
            use std::net::ToSocketAddrs;
            let _permit = permit;
            Ok::<_, io::Error>(
                (name.as_str(), port)
                    .to_socket_addrs()?
                    .take(8)
                    .collect::<Vec<_>>(),
            )
        })
        .await??;
        ensure!(!ips.is_empty(), "no addresses");
        Ok(ips)
    })
    .await
}
async fn connect(ips: &[SocketAddr]) -> Attempt<TcpStream> {
    timed(Stage::Tcp, async { Ok(TcpStream::connect(ips).await?) }).await
}
