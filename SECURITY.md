# Security Policy

## Supported Versions

Because this project is in active early development (`0.1.x`), security fixes are applied to the latest `main` branch and upcoming releases.

| Version | Supported          |
| ------- | ------------------ |
| 0.1.x   | :white_check_mark: |

## Security Model

Remote Control operates over your local network using **HTTP/3 (QUIC)** with **mutual TLS (mTLS)** and per-device cryptographic fingerprints. Because the host exposes input simulation, file transfer, and system power actions (shutdown/reboot) on the local network, security issues in transport, authentication, path handling, or command execution are treated as high priority.

## Reporting a Vulnerability

**Please do not report security vulnerabilities through public GitHub issues.**

Instead, please report them privately via:
- **Email:** ziedhrz@gmail.com
- **GitHub Private Vulnerability Reporting:** Use the "Report a vulnerability" button in the repository's **Security** tab (if enabled).

Please include:
1. A clear description of the vulnerability and its potential impact.
2. Steps to reproduce or a proof-of-concept.
3. Affected platform(s) (e.g., Windows, Android) and commit/version.

You can expect an initial acknowledgment within **72 hours**, and we will coordinate with you on a fix and disclosure timeline.
