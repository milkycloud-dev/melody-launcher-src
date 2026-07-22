# NoteBuns Launcher Technical Roadmap: Migration to v4.0

This document outlines the planned technical breaking changes, schema modifications, and infrastructure upgrades for the upcoming v4.0 release.

---

## 1. Planned Changes in v4.0

### A. Infrastructure & Protocol Upgrades
- Transition to ECIES (Elliptic Curve Integrated Encryption Scheme) or Curve25519 payload cryptography.
- Dedicated WebSocket relay channel for real-time status reporting and live sync telemetry.
- Multi-region failover network clusters.

### B. Payload & Schema Evolution
- Strict typing for all hardware diagnostic metrics.
- Sub-millisecond network latency benchmarking during launcher startup.
- Dynamic GPU metric reporting (VRAM usage, active rendering device).

### C. Client UI & UX Improvements
- Redesigned news feed with native carousel components and video preview cards.
- Modular plugin system for user customizations.

---

## 2. Backward Compatibility
- Compatibility markers and fallback schemas for v3.0.1 clients will be maintained on server-side relays until full v4.0 migration completion.
