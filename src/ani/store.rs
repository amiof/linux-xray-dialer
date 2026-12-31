use super::*;
use std::collections::BTreeMap;
use std::{fs, io::Write, path::Path};
#[derive(Default, Serialize, Deserialize, Clone)]
pub(super) struct Stats {
    pub ok: u64,
    pub failed: u64,
    pub last_ok: u64,
    pub last_failure: Option<(u64, Kind)>,
    #[serde(default)]
    previous_failures: std::collections::VecDeque<(u64, Kind)>,
    pub total_ms: u64,
}
impl Stats {
    pub fn usable(&self, at: u64) -> bool {
        self.last_ok > 0
            && self.last_ok <= at
            && at - self.last_ok < 3600
            && self.last_failure.is_none_or(|(t, _)| t < self.last_ok)
    }
    pub fn cooling(&self, at: u64) -> bool {
        self.last_failure
            .is_some_and(|(t, _)| t >= self.last_ok && t <= at && at - t < 300)
    }
    fn recent(&self) -> u64 {
        self.last_ok.max(self.last_failure.map_or(0, |x| x.0))
    }
}
#[derive(Serialize, Deserialize)]
struct Snapshot {
    version: u8,
    entries: BTreeMap<String, Stats>,
}
fn transaction(dir: &Path, key: String, event: Option<(u64, Option<Kind>)>) -> Result<Stats> {
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join("ani.lock"))?;
    // A second process may be serving Direct while the agent records recovery.
    for _ in 0..20 {
        match lock.try_lock() {
            Ok(()) => return locked_transaction(dir, key, event),
            Err(fs::TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(5)),
            Err(e) => return Err(e.into()),
        }
    }
    anyhow::bail!("ANI state busy")
}
fn locked_transaction(
    dir: &Path,
    key: String,
    event: Option<(u64, Option<Kind>)>,
) -> Result<Stats> {
    #[cfg(target_os = "linux")]
    let key = linux::scope(key);
    let path = dir.join("ani-state.json");
    let mut db = match fs::File::open(&path) {
        Ok(f) => {
            ensure!(f.metadata()?.len() <= 2_097_152, "oversized ANI state");
            serde_json::from_reader::<_, Snapshot>(io::BufReader::new(f))?
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Snapshot {
            version: 1,
            entries: BTreeMap::new(),
        },
        Err(e) => return Err(e.into()),
    };
    ensure!(
        db.version == 1 && db.entries.len() <= 512 && key.len() < 2048,
        "invalid ANI state or key"
    );
    let mut stats = db.entries.get(&key).cloned().unwrap_or_default();
    ensure!(
        stats.previous_failures.len() <= 7 && (stats.last_ok == 0 || stats.ok > 0),
        "invalid ANI counters"
    );
    if let Some((ms, kind)) = event {
        let at = now();
        stats.total_ms = stats.total_ms.saturating_add(ms);
        if let Some(k) = kind {
            stats.failed = stats.failed.saturating_add(1);
            if let Some(previous) = stats.last_failure.replace((at, k)) {
                stats.previous_failures.push_back(previous);
                while stats.previous_failures.len() > 7 {
                    stats.previous_failures.pop_front();
                }
            }
        } else {
            stats.ok = stats.ok.saturating_add(1);
            stats.last_ok = at
        }
        if db.entries.len() == 512 && !db.entries.contains_key(&key) {
            let oldest = db
                .entries
                .iter()
                .min_by_key(|(_, s)| s.recent())
                .unwrap()
                .0
                .clone();
            db.entries.remove(&oldest);
        }
        db.entries.insert(key, stats.clone());
        let tmp = dir.join("ani-state.tmp");
        if tmp.try_exists()? {
            fs::remove_file(&tmp)?
        }
        let mut out = crate::config::private(&tmp)?;
        let bytes = serde_json::to_vec(&db)?;
        ensure!(bytes.len() <= 2_097_152, "ANI state too large");
        out.write_all(&bytes)?;
        out.sync_all()?;
        drop(out);
        fs::rename(tmp, path)?;
        #[cfg(unix)]
        fs::File::open(dir)?.sync_all()?;
    }
    Ok(stats)
}
impl Engine {
    pub(super) async fn stats(
        &self,
        key: &str,
        event: Option<(u64, Option<Kind>)>,
    ) -> Result<Stats> {
        let permit = self.disk.clone().acquire_owned().await?;
        let dir = self.dir.clone();
        let key = serde_json::to_string(&(&self.settings.network, key))?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            transaction(&dir, key, event)
        })
        .await?
    }
    // Retain the permit until commit so later reads observe the queued success.
    pub(super) async fn record_success(&self, key: &str, start: Instant) {
        let ms = start.elapsed().as_millis() as u64;
        let Some(outcome) = self.plan.observe(None).outcome() else {
            return;
        };
        let permit = self
            .disk
            .clone()
            .acquire_owned()
            .await
            .expect("private semaphore");
        let dir = self.dir.clone();
        let key = serde_json::to_string(&(&self.settings.network, key)).expect("string pair");
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            if let Err(e) = transaction(&dir, key, Some((ms, outcome.err()))) {
                eprintln!("ANI profile write failed: {e}")
            }
        });
    }
    pub(super) async fn record(
        &self,
        key: &str,
        start: Instant,
        evidence: observation::SetupEvidence,
    ) {
        let ms = start.elapsed().as_millis() as u64;
        let Some(outcome) = evidence.outcome() else {
            return;
        };
        if let Err(e) = self.stats(key, Some((ms, outcome.err()))).await {
            eprintln!("ANI profile write failed: {e}")
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::{
        fs,
        hash::{DefaultHasher, Hash, Hasher},
    };
    pub(super) fn scope(key: String) -> String {
        let mut hash = DefaultHasher::new();
        use std::io::Read;
        for file in ["/proc/net/route", "/etc/resolv.conf"] {
            if let Ok(f) = fs::File::open(file) {
                let mut data = Vec::new();
                if f.take(65536).read_to_end(&mut data).is_ok() {
                    data.hash(&mut hash)
                }
            }
        }
        format!("{:x}/{key}", hash.finish())
    }
}
