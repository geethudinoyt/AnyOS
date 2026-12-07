# Security policy

## Reporting a vulnerability

Please **do not** open a public issue for a security problem.

Use GitHub's private reporting for this repository:
**Security → Advisories → Report a vulnerability**
(https://github.com/geethudinoyt/AnyOS/security/advisories/new)

Include what you did, what happened, and the version from **Settings → Updates**
or the About box. You should hear back within a few days.

## What this application does with your machine

- QEMU, VNC and SSH bind to `127.0.0.1` only; nothing listens on your network.
- The guest agent listens on the guest's QEMU NAT address, requires a per-machine
  128-bit bearer token, and cannot read outside `~/AnyOS`.
- A per-machine console password is generated at creation; there is no shipped
  default password.
- No telemetry is collected or sent anywhere.
- Downloads are checksum-verified when a hash is known.

## Supported versions

Only the latest release of `0.1.x` receives fixes. The application is unsigned
(Authenticode is pending); verify the SHA-256 of an installer against the
release notes if you downloaded it from somewhere other than the releases page.
