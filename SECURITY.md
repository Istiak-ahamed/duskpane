# Security Policy

## Reporting a Vulnerability

If you discover a security issue, unsafe display state bug, or privilege problem in Duskpane, please avoid opening a public issue with exploit details.

Instead, use GitHub's **Private Vulnerability Reporting** feature on this repository (`Security` tab -> `Report a vulnerability`), or contact the maintainer directly via GitHub.

Include:
- Duskpane version and Windows 11 build number
- Steps to reproduce
- Any relevant monitor setup details (HDR, multi-monitor, DDC/CI)

## Safety Guarantees

- Duskpane runs without administrator privileges.
- No telemetry or background network uploads are performed.
- Releases will include `SHA256SUMS.txt` checksums for verification.
