# Configuration compatibility and rollback • Phase 4 proposal

[Architecture](phase-4-architecture.md) · [Contracts](backend-interface.md)

## Verified current boundaries

src/config.rs:49–180 and 437–577 own saved Profile, imported files and VLESS validation. Profile.mode is proxy or TUN. Profile.backend is a TLS implementation. Neither is an engine ID. Fragment, Mux, routing, TUN engine, XHTTP and TLS options remain there. src/ani/settings.rs owns strict version 1 ani.json shared by desktop/src/ani.rs through a source path. Unknown fields and unsupported versions fail. The file is optional, limited to 64 KiB, and checked for Unix privacy. Engine::load validates it before filtering recovery. Direct requires a valid Direct section. The desktop saves policy before attempting bind. A failed launch can therefore leave a saved preference with no running worker.

src/ani/store.rs independently versions ani-state.json, with a stable lock, bounded entries, temporary write, sync and rename. The Linux scope hashes route and resolver files at transaction time. Each entry is setup history. The Python diagnostic document's schema 1 has separate semantics. None of these versions implies compatibility with the others.

## Proposed version policy

Phase 5 starts with a **read-only projection of existing intent**. Do not migrate files merely to wrap an existing path. Keep all v1 writers on v1 while values are representable. A future owner-approved opt-in format may be needed for independent engine choices. Use the same ani.json path and version dispatch in settings.rs. This avoids competing preference files. Do not place new fields inside v1, which strict readers would reject.

Illustrative v2 for a user who explicitly enables Direct and leaves Xray recovery disabled:

```json
{
  "version": 2,
  "revision": 1,
  "network": "",
  "direct": {
    "socks5": "127.0.0.1:1080",
    "system_dns": false,
    "hosts": {"echo.test": ["127.0.0.1"]},
    "split_hello": false,
    "urgent_sni": false
  },
  "recovery_urgent": false,
  "recovery_dns_fallback": {},
  "engines": {
    "direct": {"mode": "manual", "id": "ani.direct"},
    "xray": {"mode": "disabled"}
  }
}
```

- Reuse Direct and encrypted DNS fields, validators, fallback map and network label. In v2 only, engines.xray replaces the v1 recovery boolean. Reject both together. No duplicate enabled flag. Keep inactive options for round-trip editing. Never execute them for a disabled engine. A preference does not start a service.
- Require positive monotonic u64 revision, exact version, both selection scopes and strict tagged variants. Manual requires exactly one registered ID. Disabled and automatic reject an ID. Reject automatic activation until its phase is approved. Reject unknown fields, duplicate keys, unsupported versions, overflow, malformed options and unapproved binary paths. No command strings, credentials or persisted grants in this policy.
- Direct disabled means plain proxy forwarding under the existing allowlist and DNS policy when the user explicitly starts Direct. It never permits unrestricted access. Xray disabled means no ANI engine. Explicit Profile Fragment remains independent and visible. Ordinary Xray without transformations requires Fragment off as well. Selecting a backend neither selects TUN nor changes TLS ownership.
- Keep v1 global recovery semantics across profiles. Validate v2 requests against the selected profile at activation. A saved policy may be syntactically valid yet incompatible with a specific managed profile. Return a field-specific error and leave the running generation unchanged. No rewriting the profile to make a selection fit.

## Compatibility matrix

|Input or event|Interpretation and required outcome|
|---|---|
|No ani.json|Normal Xray preserved, Direct unavailable until configured. No file synthesized on read.|
|Valid v1 Direct section with no transforms|Project to existing Direct service and plain relay. Do not infer an active service.|
|v1 split or urgent|Use existing Direct options. Reject their combination and non-Linux urgent as today.|
|v1 recovery false with retained preferences|Disabled Xray recovery, preferences preserved.|
|v1 recovery true with native TLS|Project to manual ani.recovery, preserving current single retry and cooldown. This is not automatic backend selection.|
|v1 recovery with Fragment or managed XHTTP|Retain legacy skip behavior. Report the inapplicable TLS action separately, including opaque managed TLS. No silent claim it ran. Existing invalid managed Fragment stays invalid.|
|v2 explicit native recovery on managed TLS, or required urgent retry with Fragment|Reject Unsupported with the conflicting field and owner. No fallback to another backend.|
|Unsupported v2 backend or missing artifact|Reject before side effects. Distinguish unknown ID, unavailable build, unverified artifact and missing approval.|
|Corrupt, oversized, insecure or unknown policy|Preserve bytes, reject load as appropriate. No reset to permissive defaults. Keep known v1 cross-section validation behavior.|
|Unknown or corrupt outcome snapshot|Never treat as a successful trial. Preserve current error handling. Do not upgrade or truncate on read.|
|Older desktop or CLI with v2|Refuse migration unless both readers support it. Old readers reject v2. Restore compatible files before downgrade.|
|Concurrent editor and launcher|Revision mismatch returns StaleGeneration. Saved and active revision remain distinct. Never merge stale Direct edits over recovery changes.|

## Incremental rollout and rollback

1. **Compatibility first.** Capture sanitized golden inputs from ani.example.json, generated profiles and existing validation tests. Compare normalized fields, generated routes and active transport owners against legacy behavior. Run the adapter with legacy files only. Rolling back code requires no data conversion.
2. **Capability negotiation before writing.** Later, ask the CLI for supported schema ranges and configuration revision. A legacy client without this response stays on v1. CLI owns future migration and writes, using existing validators. The desktop retains its current v1 path until both sides support delegated edits.
3. **Explicit migration only.** Stop affected owners, acquire a stable private policy lock and reread under that lock. Compare revision or exact previously read v1 bytes. Show a redacted change summary, obtain opt-in, preserve a private byte-exact backup and record any previously absent file. Never log file contents. Refuse migration when a legacy writer could still modify the same policy.
4. **Publish atomically.** Validate target, serialize to an exclusively created sibling, reparse and compare normalized intent, flush and sync, replace atomically and sync parent where supported. Enforce owner-only directory and file permissions or Windows ACL equivalents. No symlink following. On Windows require tested replacement semantics before enabling writes. Fail closed on uncertain durability and retain recovery metadata.
5. **Activate separately.** Start against the revision that was validated. A startup failure does not mean the file write failed. Retain explicit saved versus active status. If migration activation fails, stop the new generation, restore the previous snapshot under a revision check and report both failure and rollback disposition. Never overwrite subsequent edits. A prior absence permits removing only the newly created matching file.
6. **Downgrade.** Stop affected owners and restore the prior policy before launching older binaries. A new v2-only choice cannot be losslessly projected into v1. Offer the known backup or refuse downgrade. Keep a private recovery record until the restored revision validates. Never delete unrelated user settings.

## Outcome and evidence compatibility

Preserve v1 counters and their meaning. Do not backfill verified transfer counts. A future evidence store would need an independently approved version and retention policy. Use per-attempt epoch capture, mode, owner, backend version, configuration revision, family and observer. Discard stale evidence for decision purposes on a network transition. Never join observations by wall-clock proximity or raw hostname alone. No device IDs or SSIDs in events. The current Linux hash misses some IPv6-only changes and may vary within an attempt. Until network identity is validated, mark continuity unknown. Keep lab artifacts out of runtime persistence. Versioned data beyond legacy counts is deferred.
