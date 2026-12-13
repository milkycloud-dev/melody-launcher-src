# Security Policy

## Supported Versions

Security fixes and signed releases are provided for the latest major release line:

| Version | Supported |
| --- | --- |
| 7.x | Yes |
| < 7.0 | No (please upgrade to the latest release) |

## Security Architecture

NoteBuns Launcher uses cryptographic verification across its update and integrity pipeline:

- **Self-updates**: downloaded over TLS exclusively from GitHub Releases and verified with Ed25519 signatures (`.sig`) against public keys compiled into the binary.
- **Modpack manifests & remote config**: signed with Ed25519; unsigned or tampered manifests are rejected.
- **Java runtime**: Eclipse Temurin archives downloaded over TLS and verified against compiled SHA-256 digests before safe extraction (path traversal protection enabled).
- **Telemetry payloads**: encrypted in transit with RSA-OAEP-SHA256 + AES-256-GCM over HTTPS.

## Reporting a Vulnerability

Please **do not** report security vulnerabilities through public GitHub issues.

Instead, report them privately using one of the following channels:

1. **GitHub Security Advisories** (preferred): open a private report via the **Security -> Advisories** tab of this repository.
2. **Direct email**: send details to **milky@milkycloud.online** with `[SECURITY]` in the subject line.

Please include:

- Affected version and operating system
- Clear reproduction steps or proof-of-concept
- Potential impact and any suggested mitigation

### Response Timeline

- **Acknowledgement**: within 48 hours
- **Initial triage & severity assessment**: within 5 business days
- **Fix & coordinated disclosure**: as soon as a signed patch release is published

## Antivirus False Positives

If an antivirus or EDR product flags NoteBuns Launcher, please see Section 5 of [README.md](README.md) for a full breakdown of heuristic-sensitive operations and contact **milky@milkycloud.online** for re-evaluation.
