# DevPanel

[简体中文](README.zh-CN.md) · English · MIT

A bilingual Rust + Tauri 2 desktop preview for inspecting your development environments on demand. Choose a computer in the sidebar, then filter or sort TCP listeners, services and Docker containers. The interface follows the system appearance. Select a language at the bottom of the sidebar to override the system language.

## Getting started

On Windows, extract the entire portable ZIP. Keep DevPanel.exe and WebView2Loader.dll together. The preview requires Microsoft Edge WebView2 Runtime and is unsigned. The old Windows app can coexist with this preview. The previous WPF code is under [legacy](legacy/). Its health checks and backup shortcuts have not yet moved to the new UI.

- **Windows** uses Windows PowerShell for TCP listeners, process names and services. Select a WSL distribution to inspect it. Refresh skips stopped distributions. Open terminal explicitly starts the selected distribution in its workspace or home directory.
- **Linux** uses ss and systemd where available. **macOS** uses lsof and launchctl for the current user. Permissions may hide records or process names.
- **Docker** lists containers through the host's configured CLI context. A missing CLI, inaccessible engine and empty list are different states. A listening port does not establish application health.
- **Remote Unix hosts** require the OS OpenSSH client, a verified host key and key-based login. First verify the host using your usual SSH client. Add a trusted alias or user@host in DevPanel. Use an SSH config alias for nonstandard ports or IPv6. DevPanel sends a fixed inspection script to sh, without a password prompt. The selected host must have the relevant commands in its PATH. Host addresses and language are stored in the local webview profile. Remove forgets the address, leaving SSH configuration unchanged.

Use Ctrl on Windows/Linux or Command on macOS with F to search, R to refresh, B to toggle the sidebar, and 1–3 to switch lists. Closing the window does not terminate your services. No automated service changes, database writes or background monitoring.

## Build and test

Install Rust stable and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for the target OS. No frontend install is required. Use Node.js for translation tests only.

~~~sh
cargo test --locked --no-default-features
node --check ui/app.js
node tests/messages.cjs
cargo build --locked --release
~~~

Run the native DevPanel executable in target/release. For the Windows GNU target also ship the sibling WebView2Loader.dll. A cross-build is not a native runtime test. Local integration tests query your own machine and, on Windows, an already running Ubuntu distribution. They do not connect to a remote host. Use test machines for remote validation.
