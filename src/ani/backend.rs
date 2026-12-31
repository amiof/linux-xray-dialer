//! Pure projection of already validated v1 inputs. No resource ownership here.
use super::settings::{Direct, Settings};
use crate::{Profile, config::Mode};
use anyhow::{Result, ensure};
use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Path {
    Direct,
    Xray,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Owner {
    Client,
    DirectWorker,
    RustDialer,
    XrayCore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Operation {
    SocksConnect,
    HttpConnect,
    MultiRecord,
    SniRecord,
    SniWrite,
    SplitRecord,
    UrgentSni,
    WebSocket,
    Xhttp,
    Fragment,
    Reconnect,
    StaticDns,
    FirstWriteRetry,
    UrgentRetry,
    ManagedBridge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum AccessRequirement {
    User,
    ExistingTunManager,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct OperationIdentity {
    backend: &'static str,
    operation: Operation,
    generation: u64,
}

// No issuer or privileged execution in 5A. This is never part of a descriptor,
// persisted settings, or the serialized plan.
pub struct AuthorizationGrant {
    operation: OperationIdentity,
}

impl AccessRequirement {
    fn permits(self, op: &OperationIdentity, grant: Option<&AuthorizationGrant>) -> bool {
        match self {
            Self::User => true,
            Self::ExistingTunManager => grant.is_some_and(|g| g.operation == *op),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
enum Availability {
    Compiled,
    UnsupportedOperation,
    RequiresLinux,
}

#[derive(Clone, Copy, Debug, Serialize)]
struct Descriptor {
    id: &'static str,
    path: Path,
    transport: Owner,
    tls: Owner,
    operations: &'static [Operation],
    access: AccessRequirement,
}

use Operation::*;
const DIRECT: &str = "ani.direct";
const NATIVE: &str = "xray.native";
const RECOVERY: &str = "ani.recovery";
const MANAGED: &str = "xray.managed";
const NATIVE_TRANSPORT: Descriptor = Descriptor {
    id: NATIVE,
    path: Path::Xray,
    transport: Owner::RustDialer,
    tls: Owner::RustDialer,
    operations: &[WebSocket, Xhttp, Fragment],
    access: AccessRequirement::User,
};

const REGISTRY: &[Descriptor] = &[
    Descriptor {
        id: DIRECT,
        path: Path::Direct,
        transport: Owner::DirectWorker,
        tls: Owner::Client,
        operations: &[
            SocksConnect,
            HttpConnect,
            SniRecord,
            SniWrite,
            SplitRecord,
            UrgentSni,
        ],
        access: AccessRequirement::User,
    },
    NATIVE_TRANSPORT,
    Descriptor {
        id: RECOVERY,
        operations: &[
            SniRecord,
            SniWrite,
            MultiRecord,
            Reconnect,
            StaticDns,
            FirstWriteRetry,
            UrgentRetry,
        ],
        ..NATIVE_TRANSPORT
    },
    Descriptor {
        id: MANAGED,
        path: Path::Xray,
        transport: Owner::XrayCore,
        tls: Owner::XrayCore,
        operations: &[Xhttp, ManagedBridge],
        access: AccessRequirement::User,
    },
];

fn registry(entries: &[Descriptor]) -> Result<&[Descriptor]> {
    for (i, item) in entries.iter().enumerate() {
        ensure!(
            !entries[..i].iter().any(|d| d.id == item.id),
            "duplicate backend ID"
        );
    }
    Ok(entries)
}

fn lookup(id: &str) -> Result<&'static Descriptor> {
    registry(REGISTRY)?
        .iter()
        .find(|d| d.id == id)
        .ok_or_else(|| anyhow::anyhow!("unknown backend ID"))
}

impl Descriptor {
    fn availability(&self, op: Operation, linux: bool) -> Availability {
        if !self.operations.contains(&op) {
            Availability::UnsupportedOperation
        } else if matches!(
            op,
            MultiRecord | SniRecord | SniWrite | UrgentSni | UrgentRetry
        ) && !linux
        {
            Availability::RequiresLinux
        } else {
            Availability::Compiled
        }
    }

    fn require(&self, op: Operation, generation: u64) -> Result<()> {
        let availability = self.availability(op, cfg!(target_os = "linux"));
        ensure!(
            availability == Availability::Compiled,
            "{} {op:?}: {availability:?}",
            self.id
        );
        let identity = OperationIdentity {
            backend: self.id,
            operation: op,
            generation,
        };
        ensure!(
            self.access.permits(&identity, None),
            "authorization required"
        );
        Ok(())
    }
}

/// Static capability inventory only. Compiled does not mean installed or ready.
pub fn inventory(id: Option<&str>) -> Result<serde_json::Value> {
    let entries = match id {
        Some(id) => std::slice::from_ref(lookup(id)?),
        None => registry(REGISTRY)?,
    };
    Ok(serde_json::json!({
        "platform": std::env::consts::OS,
        "backends": entries.iter().map(|d| {
            let operations = d.operations.iter().map(|&op| serde_json::json!({
                "operation": op, "availability": d.availability(op, cfg!(target_os="linux"))
            })).collect::<Vec<_>>();
            serde_json::json!({"id":d.id,"path":d.path,"transport":d.transport,
                "tls":d.tls,"access":d.access,"operations":operations})
        }).collect::<Vec<_>>()
    }))
}

// Process-local snapshot identity, not a persistent revision or startup token.
pub(super) fn next_generation() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Debug, Serialize)]
pub struct Plan {
    generation: u64,
    backend: &'static Descriptor,
    ingress: Option<Mode>,
    ingress_access: AccessRequirement,
    required: Vec<Operation>,
    recovery_requested: bool,
    recovery: Option<&'static Descriptor>,
}

impl Plan {
    pub(super) fn direct(d: &Direct, generation: u64) -> Result<Self> {
        let mut required = Vec::new();
        if d.socks5.is_some() {
            required.push(SocksConnect);
        }
        if d.http_connect.is_some() {
            required.push(HttpConnect);
        }
        if let Some(op) = super::manual::selected()? {
            ensure!(
                !d.split_hello && !d.urgent_sni,
                "ANI_METHOD conflicts with split_hello or urgent_sni"
            );
            required.push(op);
        }
        if d.split_hello {
            required.push(SplitRecord);
        }
        if d.urgent_sni {
            required.push(UrgentSni);
        }
        let plan = Self {
            generation,
            backend: lookup(DIRECT)?,
            ingress: None,
            ingress_access: AccessRequirement::User,
            required,
            recovery_requested: false,
            recovery: None,
        };
        plan.check()?;
        Ok(plan)
    }

    pub(super) fn xray(p: &Profile, settings: Option<&Settings>, generation: u64) -> Result<Self> {
        let recovery = settings.filter(|s| s.recovery);
        let mut required = vec![if p.xhttp { Xhttp } else { WebSocket }];
        if p.fragment.enabled {
            required.push(Fragment);
        }
        let backend = if p.core_tls() {
            required.push(ManagedBridge);
            lookup(MANAGED)?
        } else {
            if let Some(s) = recovery {
                required.push(Reconnect);
                if s.recovery_dns_fallback
                    .contains_key(&p.address.to_ascii_lowercase())
                {
                    required.push(StaticDns);
                }
                if let Some(op) = super::manual::selected()? {
                    required.push(op)
                } else if !p.fragment.enabled {
                    required.push(if s.recovery_urgent {
                        UrgentRetry
                    } else {
                        FirstWriteRetry
                    });
                }
            }
            lookup(NATIVE)?
        };
        let plan = Self {
            generation,
            backend,
            ingress: Some(p.mode),
            ingress_access: match p.mode {
                Mode::Proxy => AccessRequirement::User,
                Mode::Tun => AccessRequirement::ExistingTunManager,
            },
            required,
            recovery_requested: recovery.is_some(),
            recovery: if recovery.is_some() && !p.core_tls() {
                Some(lookup(RECOVERY)?)
            } else {
                None
            },
        };
        plan.check()?;
        Ok(plan)
    }

    fn check(&self) -> Result<()> {
        for &op in &self.required {
            self.require(op)?;
        }
        Ok(())
    }

    fn require(&self, op: Operation) -> Result<()> {
        let source = self
            .recovery
            .filter(|d| d.operations.contains(&op))
            .unwrap_or(self.backend);
        source.require(op, self.generation)?;
        ensure!(
            self.has(op),
            "operation incompatible with active configuration"
        );
        Ok(())
    }

    pub(super) fn provenance(&self) -> (u64, &'static str, Owner) {
        (self.generation, self.backend.id, self.backend.transport)
    }

    pub(super) fn has(&self, op: Operation) -> bool {
        self.required.contains(&op)
    }

    // Managed XHTTP still uses ANI error classification even though Xray
    // owns outer TLS and cannot use Engine::open.
    pub(super) fn recovery_requested(&self) -> bool {
        self.recovery_requested
    }
}

#[cfg(test)]
pub(super) fn test_profile() -> Profile {
    let mut config: serde_json::Value =
        serde_json::from_str(include_str!("../../config.example.json")).unwrap();
    config["xray"] = serde_json::json!(std::env::current_exe().unwrap());
    crate::config::from_file(&serde_json::to_vec(&config).unwrap()).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ani::settings;

    #[test]
    fn registration_is_ordered_unique_and_closed() {
        let ids: Vec<_> = registry(REGISTRY).unwrap().iter().map(|d| d.id).collect();
        assert_eq!(ids, [DIRECT, NATIVE, RECOVERY, MANAGED]);
        assert!(registry(&[REGISTRY[0], REGISTRY[1], REGISTRY[0]]).is_err());
        assert!(lookup("unknown").is_err());
        assert_eq!(inventory(None).unwrap(), inventory(None).unwrap());
        for id in ids {
            assert_eq!(lookup(id).unwrap().id, id);
        }
    }

    #[test]
    fn capability_is_not_permission() {
        let direct = lookup(DIRECT).unwrap();
        assert_eq!(
            direct.availability(UrgentSni, false),
            Availability::RequiresLinux
        );
        assert_eq!(direct.availability(UrgentSni, true), Availability::Compiled);
        assert_eq!(
            lookup(RECOVERY).unwrap().availability(UrgentRetry, false),
            Availability::RequiresLinux
        );
        assert_eq!(
            direct.availability(Xhttp, true),
            Availability::UnsupportedOperation
        );
        assert!(lookup(MANAGED).unwrap().require(Fragment, 1).is_err());
        let identity = |generation| OperationIdentity {
            backend: NATIVE,
            operation: WebSocket,
            generation,
        };
        let grant = AuthorizationGrant {
            operation: identity(2),
        };
        let access = AccessRequirement::ExistingTunManager;
        assert!(!access.permits(&identity(2), None));
        assert!(!access.permits(&identity(1), Some(&grant)));
        assert!(access.permits(&identity(2), Some(&grant)));
    }

    #[test]
    fn snapshot_preserves_direct_and_rejects_invalid_settings() {
        let mut cfg = settings::parse(include_bytes!(
            "../../docs/adaptive-network/ani.example.json"
        ))
        .unwrap();
        let d = cfg.direct.as_mut().unwrap();
        let plan = Plan::direct(d, 12).unwrap();
        d.split_hello = true;
        assert_eq!(plan.provenance(), (12, DIRECT, Owner::DirectWorker));
        assert_eq!(plan.backend.tls, Owner::Client);
        assert_eq!(plan.required, [SocksConnect, HttpConnect]);
        assert!(plan.require(SplitRecord).is_err());
        assert!(Plan::direct(d, 13).unwrap().has(SplitRecord));
        d.urgent_sni = true;
        assert!(settings::parse(&serde_json::to_vec(&cfg).unwrap()).is_err());
        for bad in [
            r#"{"version":2}"#,
            r#"{"version":1,"engines":{}}"#,
            r#"{"version":1,"direct":{"system_dns":true,"extra":true}}"#,
        ] {
            assert!(settings::parse(bad.as_bytes()).is_err());
        }
    }

    #[test]
    fn missing_disabled_and_fragmented() {
        let mut p = test_profile();
        let disabled = settings::parse(br#"{"version":1,"recovery":false}"#).unwrap();
        for s in [None, Some(&disabled)] {
            let plan = Plan::xray(&p, s, 1).unwrap();
            assert_eq!(plan.required, [WebSocket]);
            assert_eq!(plan.ingress, Some(Mode::Proxy));
            assert!(!plan.recovery_requested());
            assert!(plan.require(Reconnect).is_err());
        }
        let on = settings::parse(br#"{"version":1,"recovery":true,"recovery_dns_fallback":{"example.com":["127.0.0.1"]}}"#).unwrap();
        let original = Plan::xray(&p, Some(&on), 2).unwrap();
        p.fragment.enabled = true;
        p.mode = Mode::Tun;
        let before = serde_json::to_value(&p).unwrap();
        let fragmented = Plan::xray(&p, Some(&on), 3).unwrap();
        assert_eq!(before, serde_json::to_value(&p).unwrap());
        assert_eq!(fragmented.ingress, Some(Mode::Tun));
        assert_eq!(
            fragmented.ingress_access,
            AccessRequirement::ExistingTunManager
        );
        assert!(original.has(FirstWriteRetry));
        assert!(!original.has(Fragment));
        assert_eq!(
            fragmented.required,
            [WebSocket, Fragment, Reconnect, StaticDns]
        );
        assert!(fragmented.require(FirstWriteRetry).is_err());
    }

    #[test]
    fn managed_transport_preserves_classification_but_has_no_native_setup() {
        let mut p = test_profile();
        let s = settings::parse(br#"{"version":1,"recovery":true}"#).unwrap();
        p.xhttp = true;
        let native = Plan::xray(&p, Some(&s), 1).unwrap();
        assert_eq!(native.backend.tls, Owner::RustDialer);
        assert!(native.has(Xhttp));
        assert!(native.has(FirstWriteRetry));
        p.pcs = "ab".repeat(32);
        p.validate().unwrap();
        let managed = Plan::xray(&p, Some(&s), 2).unwrap();
        assert_eq!(managed.backend.tls, Owner::XrayCore);
        assert_eq!(managed.required, [Xhttp, ManagedBridge]);
        assert!(managed.recovery_requested());
        assert!(managed.require(UrgentRetry).is_err());
        assert!(managed.require(Reconnect).is_err());
        p.fragment.enabled = true;
        assert!(p.validate().is_err());
        assert!(Plan::xray(&p, Some(&s), 3).is_err());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn urgent_preferences_are_independent() {
        let settings = settings::parse(br#"{"version":1,"recovery":true,"recovery_urgent":true,
        "direct":{"socks5":"127.0.0.1:1080","system_dns":false,"hosts":{"echo.test":["127.0.0.1"]}}}"#).unwrap();
        let mut p = test_profile();
        assert!(Plan::xray(&p, Some(&settings), 1).unwrap().has(UrgentRetry));
        assert!(
            !Plan::direct(settings.direct.as_ref().unwrap(), 1)
                .unwrap()
                .has(UrgentSni)
        );
        p.fragment.enabled = true;
        assert!(!Plan::xray(&p, Some(&settings), 2).unwrap().has(UrgentRetry));
    }
}
