# DevPanel

[简体中文](README.zh-CN.md) · English · MIT

DevPanel combines Git projects and development environments in one bilingual Rust and Tauri desktop app. Switch between Projects and Environments in the sidebar. The two views load independently and share one language setting.

<!-- gallery -->

[Download](https://github.com/yemuysy/devpanel/releases/latest) · [All releases](https://github.com/yemuysy/devpanel/releases)

[![CI](https://github.com/yemuysy/devpanel/actions/workflows/check.yml/badge.svg)](https://github.com/yemuysy/devpanel/actions) [![Release](https://img.shields.io/github/v/release/yemuysy/devpanel)](https://github.com/yemuysy/devpanel/releases) [![MIT](https://img.shields.io/badge/license-MIT-25805f)](LICENSE)

![Inspect local ports and processes](docs/screenshots/en/overview.png)

App interface shown with sample data.

## Check Docker containers in Ubuntu

![Check Docker containers in Ubuntu](docs/screenshots/en/detail.png)

<!-- /gallery -->

## Projects

![Git status and GitHub activity](docs/screenshots/en/projects.png)

Open **Projects** to add a trusted Git root, view branches, changes and recent commits, and open your editor or terminal. Select **Local environment** or **Ubuntu environment** to inspect its host. Return to Projects to keep your filter and selection. Checking GitHub builds and releases sends the public repository name to GitHub only on request. This requires curl. Git may run filters configured by a repository.

The Projects view replaces [ProjectHub](https://github.com/yemuysy/projecthub). The first time you open it, DevPanel copies an existing ProjectHub/settings.json to DevPanel/projects.json in local application data if the destination does not exist. The original file is preserved. Removing an entry keeps the repository.

DevPanel 0.3.6 lists saved projects first. Branches and counts appear as Git finishes each check. The selected project shows its total change count, the first 100 entries and up to seven recent commits. Counts use Git’s normal grouping of untracked directories. The change list labels modified and untracked files and distinguishes staged changes from further edits. Untracked items are outside Git’s index. Conflicts include the reason. Renames and copies show both paths and count once. Git supplies names separately, preserving spaces, Unicode and literal arrows. Each record has a 16 KiB preview limit with an ellipsis for clipped paths. Choose **Stop reading** to cancel pending Git checks, then **Refresh** to retry. Switching pages or hiding the window cancels pending checks. Returning to the page resumes incomplete reads.

On Windows, start Ubuntu first and open **Projects → Import WSL**. Enter an absolute Linux directory or paste an Ubuntu share path from File Explorer. Press Enter or choose **Import** to scan this folder and up to four levels below it. The scan skips nested folders named `target` to avoid importing build fixtures. You can select such a folder or a repository inside it directly. Previously saved entries remain in the list. Only import trusted repositories. Existing projects are kept and duplicates are skipped. Select **Use as the default import folder** to remember the path after a successful scan. It is selected initially when there is no saved path. Leave it unchecked for a single import. Before import or refresh, DevPanel checks the running list. If Ubuntu is stopped, start it and refresh. If the check times out, access is denied or WSL is unavailable, Projects reports that error and skips the command. Fix the reported issue and press **Ctrl+R**. On the Environments page, refreshing after a failed check keeps the selected distribution when it reappears. A distribution that stops between the check and the command may still start again.

![Choose the Ubuntu folder for Git projects](docs/screenshots/en/import-wsl.png)

Use Ctrl (Command on macOS) with Shift+P for Projects, Shift+E for Environments, F for search or R for refresh. The last view and language persist across restarts.


Enable 30-second refresh for the visible host. Filtering, errors and dialogs suspend polling. Changing hosts turns it off. Confirm a single start or stop for local Docker sockets or recognized Windows and systemd database and web services, including running WSL targets. SSH remains read-only. No elevation. On a recognized PostgreSQL listener on 5432, run pg_isready against loopback to test readiness. No SQL is run. A listening port alone is inconclusive.

## Settings

![Language, import defaults and updates](docs/screenshots/en/settings.png)

On Windows and Linux, choose **Settings…** at the bottom of the sidebar or press Ctrl+Comma. On macOS, use **DevPanel → Settings…** or Command+Comma. Select System default, Simplified Chinese or English. Windows also offers a default Ubuntu import folder. Editing the default never scans a folder or starts Ubuntu. Press Enter or leave the field to apply it. Clear the field for a blank default.

Upgrades keep your existing language and folder. Press Esc or choose Done to finish the current folder check. An invalid folder stays open for editing. If storage fails, check permissions and free space, then choose Retry save. Discard Unsaved Changes returns you to your task and keeps preferences already saved. Pressing Enter to select an IME candidate leaves a pending edit or import in place.

Closing DevPanel stops inspection. It has no login item or background service.

## Getting started

On Windows, extract the full portable ZIP. Keep any included WebView2Loader.dll next to DevPanel.exe. Microsoft Edge WebView2 Runtime is required. Windows builds are unsigned.

- **Windows** uses Windows PowerShell for TCP listeners, process names and services. Select a WSL distribution to inspect it. Refresh skips distributions reported as stopped. Open terminal explicitly starts the selected distribution in its workspace or home directory.
- **Linux** uses ss and systemd where available. **macOS** uses lsof and launchctl for the current user. Permissions may hide records or process names.
- **Docker** lists containers through the host's configured CLI context. A missing CLI, inaccessible engine and empty list are different states. A listening port does not establish application health.
- **Remote Unix hosts** require the OS OpenSSH client, a verified host key and key-based login. First verify the host using your usual SSH client. Add a trusted alias or user@host in DevPanel. Use an SSH config alias for nonstandard ports or IPv6. DevPanel sends a fixed inspection script to sh, without a password prompt. The selected host must have the relevant commands in its PATH. Host addresses and language are stored in the local webview profile. Remove forgets the address, leaving SSH configuration unchanged.

Use Ctrl on Windows/Linux or Command on macOS with F to search, R to refresh, B to toggle the sidebar, and 1–3 to switch lists. Closing the window does not terminate your services. No automated service changes, database writes or background monitoring.

## Build and test

Install Rust stable and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for the target OS. No frontend install is required. Use Node.js for translation tests only.

~~~sh
cargo test --locked --no-default-features
node --check ui/app.js
node --check ui/projects.js
node --check ui/settings.js
node tests/messages.cjs
node --test tests/settings-close.cjs
cargo build --locked --release
~~~

Run the native DevPanel executable in target/release. For the Windows GNU target also ship the sibling WebView2Loader.dll. A cross-build is not a native runtime test. Local integration tests query your own machine and, on Windows, an already running Ubuntu distribution. They do not connect to a remote host. Use test machines for remote validation.

## Updates and recovery

Open **Settings… → Version & updates** to check stable releases on demand. The Windows x64 portable updater checks the archive against the SHA-256 digest published by GitHub. The digest is not a code signature. Finish active tasks, close the app, check the destination and type YES to replace the executable. Extract a full release separately when dependencies change.

The previous executable is kept under Versions. Select Restore previous in the version dialog. If startup fails, exit all instances, save the current executable separately and copy the desired version back under its original filename. Rollback covers the main binary only. User files and settings are separate. No rollback exists on a fresh install.

Main branch builds produce test packages. Push a matching vX.Y.Z tag to publish after required checks pass. Windows packages are unsigned. macOS packages use ad hoc signing without notarization.
