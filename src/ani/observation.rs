//! Bounded runtime evidence. No profile, endpoint, clock inference or error text.
use super::{
    Failure, Kind, Stage,
    backend::{Owner, Plan},
};
use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
enum Observation<T> {
    Observed(T),
    Opaque,
    Unavailable,
    Unmeasured,
}

#[derive(Clone, Copy, Debug, Serialize)]
enum Attribution {
    Unknown,
}

#[derive(Clone, Copy, Debug, Serialize)]
enum Origin {
    Runtime,
}

#[derive(Clone, Copy, Debug, Serialize)]
enum Observer {
    DirectConnect,
    NativeSetup,
    ManagedBridge,
}

// Setup sites have no service status or application verifier. Separate fields
// prevent local readiness, a successful handshake and delivery being conflated.
#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct SetupEvidence {
    generation: u64,
    origin: Origin,
    backend: &'static str,
    observer: Observer,
    owner: Owner,
    lifecycle_running: Observation<bool>,
    service_healthy: Observation<bool>,
    transport_ready: Observation<bool>,
    setup_ok: Observation<bool>,
    outer_tls_us: Observation<u64>,
    transfer_verified: Observation<bool>,
    symptom: Option<(Stage, Kind)>,
    attribution: Attribution,
}

impl Plan {
    pub(super) fn observe(&self, failure: Option<&Failure>) -> SetupEvidence {
        use Observation::*;
        let (generation, backend, owner) = self.provenance();
        let (observer, outer_tls_us) = match owner {
            Owner::DirectWorker | Owner::Client => (Observer::DirectConnect, Unavailable),
            Owner::XrayCore => (Observer::ManagedBridge, Opaque),
            Owner::RustDialer => (Observer::NativeSetup, Unmeasured),
        };
        SetupEvidence {
            generation,
            origin: Origin::Runtime,
            backend,
            observer,
            owner,
            lifecycle_running: Unmeasured,
            service_healthy: Unmeasured,
            transport_ready: Unmeasured,
            setup_ok: if owner == Owner::XrayCore {
                Opaque
            } else {
                Observed(failure.is_none())
            },
            outer_tls_us,
            transfer_verified: Unmeasured,
            symptom: failure.map(|f| (f.stage, f.kind)),
            attribution: Attribution::Unknown,
        }
    }
}

impl SetupEvidence {
    // Only an observed setup can contribute to the v1 setup counters.
    pub(super) fn outcome(self) -> Option<Result<(), Kind>> {
        match (self.setup_ok, self.symptom) {
            (Observation::Observed(true), None) => Some(Ok(())),
            (Observation::Observed(false), Some((_, kind))) => Some(Err(kind)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ani::{backend::test_profile, settings};
    #[test]
    fn setup_is_not_delivery_and_opaque_is_not_success() {
        let cfg = settings::parse(include_bytes!(
            "../../docs/adaptive-network/ani.example.json"
        ))
        .unwrap();
        let direct = Plan::direct(cfg.direct.as_ref().unwrap(), 5)
            .unwrap()
            .observe(None);
        assert_eq!(direct.outcome(), Some(Ok(())));
        assert_eq!(direct.outer_tls_us, Observation::Unavailable);
        assert_eq!(direct.transfer_verified, Observation::Unmeasured);
        let mut p = test_profile();
        let native = Plan::xray(&p, None, 6).unwrap().observe(None);
        assert_eq!(native.outer_tls_us, Observation::Unmeasured);
        assert_eq!(native.transfer_verified, Observation::Unmeasured);
        p.xhttp = true;
        p.ech = "fixture".into();
        let managed = Plan::xray(&p, None, 7).unwrap().observe(None);
        assert_eq!(managed.outer_tls_us, Observation::Opaque);
        assert_eq!(managed.outcome(), None);
    }

    #[test]
    fn no_raw_error_or_personal_profile_in_evidence() {
        let p = test_profile();
        let plan = Plan::xray(&p, None, 9).unwrap();
        let f = Failure::new(Stage::Tls, Kind::Reset, anyhow::anyhow!("private-token"));
        let event = plan.observe(Some(&f));
        assert_eq!(event.outcome(), Some(Err(Kind::Reset)));
        let data = serde_json::to_value(event).unwrap();
        assert_eq!(data["generation"], 9);
        assert_eq!(data["origin"], "Runtime");
        assert_eq!(data["backend"], "xray.native");
        assert_eq!(data["observer"], "NativeSetup");
        assert_eq!(data["owner"], "RustDialer");
        assert_eq!(data["attribution"], "Unknown");
        let raw = data.to_string();
        assert!(raw.len() < 512);
        for secret in [&p.id, &p.host, "private-token"] {
            assert!(!raw.contains(secret));
        }
    }
}
