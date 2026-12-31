use super::*;
use crate::{Profile, config::Fragment, tls};
use tokio_tungstenite::tungstenite::Error as WsError;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Strategy {
    Original,
    Reconnect,
    StaticDns,
    FirstWrite,
    UrgentSni,
}
fn select(f: &Failure, fragmented: bool) -> Option<Strategy> {
    match (f.stage, f.kind) {
        (Stage::Tcp, Kind::Timeout | Kind::Reset) => Some(Strategy::Reconnect),
        (Stage::Tls, Kind::Timeout | Kind::Reset) if !fragmented => Some(Strategy::FirstWrite),
        _ => None,
    }
}
impl Engine {
    async fn run<T, F: Future<Output = Attempt<T>>>(
        &self,
        key: &str,
        fragmented: bool,
        fallback: bool,
        mut attempt: impl FnMut(Strategy) -> F,
    ) -> Result<T> {
        let start = Instant::now();
        let first = attempt(Strategy::Original).await;
        let original = format!("{key}/Original");
        let mut failure = match first {
            Ok(v) => {
                self.record_success(&original, start).await;
                return Ok(v);
            }
            Err(f) => f,
        };
        self.record(&original, start, self.plan.observe(Some(&failure)))
            .await;
        let strategy = if failure.stage == Stage::Dns && fallback {
            Some(Strategy::StaticDns)
        } else {
            match select(&failure, fragmented) {
                Some(Strategy::FirstWrite) if self.plan.has(backend::Operation::UrgentRetry) => {
                    Some(Strategy::UrgentSni)
                }
                other => other,
            }
        };
        failure.retryable = strategy.is_some();
        let err = failure.report();
        let Some(strategy) = strategy else {
            return Err(err);
        };
        let key = format!("{key}/{strategy:?}");
        let stats = match self.stats(&key, None).await {
            Ok(s) => s,
            Err(e) => {
                eprintln!("ANI profile read failed: {e}");
                return Err(err);
            }
        };
        if stats.cooling(now()) {
            return Err(err);
        }
        let _trial = if stats.usable(now()) {
            None
        } else {
            let guard = self.trial.lock().await;
            let latest = self.stats(&key, None).await?;
            if latest.cooling(now()) {
                return Err(err);
            }
            if latest.usable(now()) {
                None
            } else {
                tokio::time::sleep(Duration::from_millis(150)).await;
                Some(guard)
            }
        };
        let start = Instant::now();
        let result = attempt(strategy).await;
        self.record(&key, start, self.plan.observe(result.as_ref().err()))
            .await;
        result.map_err(Failure::report)
    }
    pub async fn open(&self, p: &Profile, c: &tls::Connector) -> Result<Box<dyn tls::Stream>> {
        let fallback = self
            .settings
            .recovery_dns_fallback
            .get(&p.address.to_ascii_lowercase());
        let manual = [
            backend::Operation::MultiRecord,
            backend::Operation::SniWrite,
            backend::Operation::SniRecord,
        ]
        .into_iter()
        .find(|op| self.plan.has(*op));
        let early = self.settings.recovery_split_prefix.unwrap_or(
            self.settings.recovery_urgent
                || matches!(
                    manual,
                    Some(backend::Operation::SniWrite | backend::Operation::SniRecord)
                ),
        );
        let key = serde_json::to_string(&(
            "recovery",
            &p.address,
            p.port,
            p.tls_name(),
            &p.host,
            p.xhttp,
            p.backend,
            p.fragment,
            fallback,
        ))?;
        let key = manual.map_or_else(|| key.clone(), |op| format!("{key}/{op:?}"));
        let key = match super::manual::record_size() {
            Some(size) => format!("{key}/{size}"),
            None => key,
        };
        let key = if self.settings.recovery_split_prefix.is_some() {
            format!("{key}/prefix-{early}")
        } else {
            key
        };
        self.run(
            &key,
            p.fragment.enabled || manual.is_some(),
            fallback.is_some(),
            |strategy| async move {
                let ips = match (strategy, fallback) {
                    (Strategy::StaticDns, Some(ips)) => {
                        ips.iter().map(|ip| SocketAddr::new(*ip, p.port)).collect()
                    }
                    _ => addresses(&p.address, p.port).await?,
                };
                let tcp = connect(&ips).await?;
                tcp.set_nodelay(true)
                    .map_err(|e| Failure::classify(Stage::Tcp, e.into()))?;
                if manual.is_some()
                    || (early
                        && !self.settings.recovery_urgent
                        && !p.fragment.enabled
                        && strategy != Strategy::FirstWrite)
                {
                    return timed(
                        Stage::Tls,
                        c.connect(
                            p.tls_name(),
                            super::manual::Stream::xray(tcp, manual, early),
                        ),
                    )
                    .await;
                }
                #[cfg(target_os = "linux")]
                if strategy == Strategy::UrgentSni {
                    return timed(
                        Stage::Tls,
                        c.connect(p.tls_name(), hello::UrgentHello::new(tcp, early)),
                    )
                    .await;
                }
                let fragment = if strategy == Strategy::FirstWrite {
                    Fragment {
                        enabled: true,
                        ..Default::default()
                    }
                } else {
                    p.fragment
                };
                timed(Stage::Tls, crate::dialer::handshake(p, c, tcp, fragment)).await
            },
        )
        .await
    }
}
pub fn ws(e: WsError) -> anyhow::Error {
    let status = match &e {
        WsError::Http(r) => Some(r.status().as_u16()),
        _ => None,
    };
    let mut f = Failure::classify(Stage::Upgrade, e.into());
    if let Some(code) = status {
        f.kind = Kind::Rejected;
        f.status = Some(code);
    }
    f.report()
}
pub fn http(status: hyper::StatusCode) -> anyhow::Error {
    let mut f = Failure::new(
        Stage::Http,
        Kind::Rejected,
        anyhow::anyhow!("XHTTP status {status}"),
    );
    f.status = Some(status.as_u16());
    f.report()
}
pub fn timeout(e: tokio::time::error::Elapsed) -> anyhow::Error {
    Failure::new(Stage::Transport, Kind::Timeout, e.into()).report()
}
pub fn transport(e: hyper::Error) -> anyhow::Error {
    Failure::classify(Stage::Transport, e.into()).report()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tokio::time::timeout;
    fn fixture() -> Engine {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&dir).unwrap();
        let settings = Settings {
            version: 1,
            recovery: true,
            recovery_urgent: false,
            recovery_split_prefix: None,
            direct: None,
            network: String::new(),
            recovery_dns_fallback: Default::default(),
        };
        Engine {
            dir,
            plan: backend::Plan::xray(&backend::test_profile(), Some(&settings), 1).unwrap(),
            settings,
            trial: Default::default(),
            disk: Arc::new(tokio::sync::Semaphore::new(1)),
        }
    }
    fn failure(stage: Stage, kind: Kind) -> Failure {
        Failure::new(stage, kind, anyhow::anyhow!("fixture"))
    }
    #[test]
    fn classification() {
        use io::ErrorKind as E;
        for (stage, source, kind) in [
            (Stage::Dns, E::NotFound, Kind::Dns),
            (Stage::Tcp, E::TimedOut, Kind::Timeout),
            (Stage::Tcp, E::ConnectionRefused, Kind::Unavailable),
            (Stage::Tcp, E::NetworkDown, Kind::Offline),
            (Stage::Tls, E::InvalidData, Kind::Handshake),
            (Stage::Tls, E::ConnectionReset, Kind::Reset),
            (Stage::Upgrade, E::Other, Kind::Upgrade),
        ] {
            let f = Failure::classify(stage, io::Error::from(source).into());
            assert_eq!(f.kind, kind);
            assert_eq!(f.retryable, select(&f, false).is_some());
        }
        let cert = Failure::classify(
            Stage::Tls,
            anyhow::anyhow!("untrusted").context(tls::Certificate),
        );
        assert_eq!(cert.kind, Kind::Certificate);
        assert!(select(&cert, false).is_none());
        assert!(select(&failure(Stage::Http, Kind::Rejected), false).is_none());
        assert!(select(&failure(Stage::Tls, Kind::Reset), true).is_none());
    }
    #[tokio::test]
    async fn baseline_retry_cooldown_and_cancel() {
        let e = fixture();
        let fallback = e
            .run("dns", false, true, |s| async move {
                if s == Strategy::Original {
                    Err(failure(Stage::Dns, Kind::Dns))
                } else {
                    Ok(s)
                }
            })
            .await
            .unwrap();
        assert_eq!(fallback, Strategy::StaticDns);
        assert_eq!(
            http(hyper::StatusCode::FORBIDDEN).downcast_ref::<Kind>(),
            Some(&Kind::Rejected)
        );
        let ok = e
            .run("healthy", false, false, |s| std::future::ready(Ok(s)))
            .await
            .unwrap();
        assert_eq!(ok, Strategy::Original);
        for (key, kind, expected) in [
            ("bad", Kind::Certificate, 1),
            ("retry", Kind::Reset, 2),
            ("retry", Kind::Reset, 1),
        ] {
            let mut calls = 0;
            let r = e
                .run(key, false, false, |_| {
                    calls += 1;
                    std::future::ready(Err::<(), _>(failure(Stage::Tls, kind)))
                })
                .await;
            assert!(r.is_err());
            assert_eq!(calls, expected);
        }
        let result = e
            .run("good", false, false, |s| async move {
                if s == Strategy::Original {
                    Err(failure(Stage::Tls, Kind::Reset))
                } else {
                    Ok(s)
                }
            })
            .await
            .unwrap();
        assert_eq!(result, Strategy::FirstWrite);
        let s = e.stats("good/FirstWrite", None).await.unwrap();
        assert!(s.usable(now()));
        assert!(!s.usable(s.last_ok + 3600));
        assert!(
            timeout(
                Duration::from_millis(10),
                e.run("cancel", false, false, |_| std::future::pending::<
                    Attempt<()>,
                >())
            )
            .await
            .is_err()
        );
        assert_eq!(e.stats("cancel/Original", None).await.unwrap().ok, 0);
        fs::remove_dir_all(e.dir).unwrap()
    }
    #[tokio::test]
    async fn concurrent_cold_recovery_and_network_change() {
        let mut e = fixture();
        let outcomes = futures_util::future::join_all((0..4).map(|_| {
            e.run("same", false, false, |s| async move {
                if s == Strategy::Original {
                    Err(failure(Stage::Tls, Kind::Reset))
                } else {
                    Ok(s)
                }
            })
        }))
        .await;
        assert!(
            outcomes
                .iter()
                .all(|v| matches!(v, Ok(Strategy::FirstWrite)))
        );
        assert_eq!(e.stats("same/FirstWrite", None).await.unwrap().ok, 4);
        e.settings.network = "other".into();
        assert_eq!(e.stats("same/FirstWrite", None).await.unwrap().ok, 0);
        fs::remove_dir_all(e.dir).unwrap()
    }
    #[tokio::test]
    async fn cancellation_drops_pending_stages() {
        for stage in [
            Stage::Dns,
            Stage::Tcp,
            Stage::Tls,
            Stage::Upgrade,
            Stage::Http,
        ] {
            let (tx, rx) = tokio::sync::oneshot::channel::<()>();
            let op = timed(stage, async move {
                let _tx = tx;
                std::future::pending::<Result<()>>().await
            });
            assert!(timeout(Duration::from_millis(5), op).await.is_err());
            assert!(rx.await.is_err());
        }
    }
    #[tokio::test]
    async fn snapshot_concurrency_restart_and_corruption() {
        let e = fixture();
        let results =
            futures_util::future::join_all((0..12).map(|_| e.stats("host", Some((3, None))))).await;
        assert!(results.iter().all(Result::is_ok));
        let dir = e.dir.clone();
        drop(e);
        let e = Engine {
            dir: dir.clone(),
            settings: serde_json::from_str(r#"{"version":1}"#).unwrap(),
            plan: backend::Plan::xray(&backend::test_profile(), None, 1).unwrap(),
            trial: Default::default(),
            disk: Arc::new(tokio::sync::Semaphore::new(1)),
        };
        assert_eq!(e.stats("host", None).await.unwrap().ok, 12);
        let path = dir.join("ani-state.json");
        let mut old: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        for row in old["entries"].as_object_mut().unwrap().values_mut() {
            row.as_object_mut().unwrap().remove("previous_failures");
        }
        fs::write(&path, serde_json::to_vec(&old).unwrap()).unwrap();
        assert_eq!(e.stats("host", Some((1, None))).await.unwrap().ok, 13);
        for invalid in ["{", r#"{"version":2,"entries":{}}"#] {
            let path = dir.join("ani-state.json");
            fs::write(&path, invalid).unwrap();
            assert!(e.stats("host", Some((1, None))).await.is_err());
            assert_eq!(fs::read_to_string(path).unwrap(), invalid)
        }
        fs::remove_dir_all(dir).unwrap()
    }
}
