# Remote Control

[![CI](https://github.com/TBG101/Remote-Desktop-Shutdown-Windows/actions/workflows/ci.yml/badge.svg)](https://github.com/TBG101/Remote-Desktop-Shutdown-Windows/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

A fast, lightweight, **all-in-one cross-platform** local-network remote control and file transfer application built with **Tauri v2**, **React**, **TypeScript**, and **Rust**.

Every device runs the **same unified app**—no separate mobile or desktop companion app required. Install it on your Windows/desktop PC and Android device to discover peers over LAN, control your desktop with a multi-touch trackpad, keyboard, media, and power actions, and send files between any devices over **HTTP/3 (QUIC)** with **mutual TLS (mTLS)**.

## Features

- **Automatic LAN Discovery (mDNS):** Discovers nearby desktop and mobile devices automatically on the local network with unique cryptographic device fingerprints.
- **HTTP/3 (QUIC) + mTLS Transport:** Low-latency, encrypted peer-to-peer communication using `quinn`, `h3`, and `rustls`.
- **Multi-Touch Trackpad & Input:** Cursor movement, left/right click, scrolling, pinch-to-zoom, multi-touch gestures, and text/keyboard input.
- **Media & System Controls:** Volume up/down/mute, media playback controls, and remote **Shutdown** / **Reboot** commands.
- **Encrypted File Transfer & History:** Send files between desktop and mobile devices with live progress tracking, cancellation support, and persistent download history.
- **Desktop System Tray & Autostart:** Runs quietly in the system tray on desktop and supports automatic startup.
- **Adaptive UI:** Automatically tailors controls based on the target device type (e.g., upload-only mode when targeting mobile devices).

## Tech Stack

- **Frontend:** React 19, TypeScript, Tailwind CSS v4, Vite, Lucide Icons
- **Backend / Native:** Tauri v2, Rust (`quinn`, `h3`, `rustls`, `rcgen`, `mdns-sd`, `enigo`, `tokio`)
- **Targets:** Windows (Desktop) & Android (via Tauri Mobile)

## Getting Started

### Prebuilt Releases

Download the latest installer or binary from the [Releases](https://github.com/TBG101/Remote-Desktop-Shutdown-Windows/releases) page.

### Building from Source

#### Prerequisites

- [Node.js](https://nodejs.org/) (v20+) and `npm`
- [Rust](https://rustup.rs/) (stable toolchain)
- [Tauri v2 System Prerequisites](https://v2.tauri.app/start/prerequisites/)
- *(Optional, for Android)* Android SDK, NDK, and Java 17+

#### Run in Development

```bash
git clone https://github.com/TBG101/Remote-Desktop-Shutdown-Windows.git
cd Remote-Desktop-Shutdown-Windows
npm install

# Desktop
npm run tauri dev

# Android (requires Android SDK/NDK configured)
npm run tauri android dev
```

#### Build for Production

```bash
# Desktop
npm run tauri build

# Android (requires Android SDK/NDK configured)
npm run tauri android build
```

## Project Structure

```text
├── src/                  # React + TypeScript frontend
│   ├── api/              # Tauri IPC bindings & shared types
│   ├── components/       # UI components (touchpad, device cards, dialogs)
│   └── screens/          # Home, Device control, and Download History screens
├── src-tauri/            # Rust backend & Tauri configuration
│   └── src/
│       ├── client/       # mDNS discovery, QUIC remote & file transfer clients
│       ├── host/         # QUIC/HTTP3 server, input simulation, power & transfer host
│       ├── protocol/     # Shared command & payload definitions
│       ├── identity.rs   # Device identity & fingerprint generation
│       └── tls.rs        # Self-signed mTLS certificate setup
└── .github/              # Issue/PR templates, Dependabot, and CI workflows
```

## Contributing

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) and our [Code of Conduct](CODE_OF_CONDUCT.md) before submitting an issue or pull request.

## Security

If you discover a security vulnerability, please report it privately as described in [SECURITY.md](SECURITY.md).

## License

This project is licensed under the **MIT License** — see the [LICENSE](LICENSE) file for details.

## Contact

Questions or feedback? Reach out at **ziedhrz@gmail.com** or open a GitHub issue.
