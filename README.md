# Slop meter

How much slop did you merge today? A menu bar app for macOS, Windows and Linux that shows your merged MRs or PRs and changed lines across every project on GitLab or GitHub.

Each repository is a building that grows with the lines you changed. Every lit window in the tower is a merged MR.

## Install

Each line downloads the latest release and starts it. Later, start it with `slop-meter`.

macOS (Apple silicon):

```bash
curl -LsSf https://github.com/yuvald-sweet-security/slop-dashboard/releases/latest/download/slop-meter-installer.sh | sh && ~/.cargo/bin/slop-meter
```

Linux (x86-64):

```bash
curl -LsSf https://github.com/yuvald-sweet-security/slop-dashboard/releases/latest/download/slop-meter-installer.sh | sh && ~/.cargo/bin/slop-meter
```

Windows (x86-64, PowerShell):

```powershell
irm https://github.com/yuvald-sweet-security/slop-dashboard/releases/latest/download/slop-meter-installer.ps1 | iex; & "$HOME\.cargo\bin\slop-meter.exe"
```

On Linux that needs WebKitGTK 4.1, GTK 3 and libayatana-appindicator. The packages install them for you.

Arch Linux:

```bash
wget https://github.com/yuvald-sweet-security/slop-dashboard/releases/latest/download/slop-meter-x86_64.pkg.tar.zst && sudo pacman -U slop-meter-x86_64.pkg.tar.zst
```

Debian and Ubuntu:

```bash
wget https://github.com/yuvald-sweet-security/slop-dashboard/releases/latest/download/slop-meter-amd64.deb && sudo apt install ./slop-meter-amd64.deb
```

To build it yourself, with Rust and, on Linux, the development packages of those libraries:

```bash
cargo install --locked --git https://github.com/yuvald-sweet-security/slop-dashboard.git
```

## Use

The app reads your merges through a command-line tool that you have to be logged in to:

| | Tool | Log in |
|---|---|---|
| `slop-meter` or `slop-meter --gitlab` | [`glab`](https://gitlab.com/gitlab-org/cli) | `glab auth login` |
| `slop-meter --github` | [`gh`](https://cli.github.com) | `gh auth login` |

GitLab mode uses `glab`'s default server. To change it, run `glab config set -g host gitlab.example.com`. Both modes can run at the same time, each with its own menu bar icon.

Closing the window leaves the app in the menu bar. Its menu has Open, Sync Now, Start at Login and Quit.

To look at another day, pass its date. This also works while the app is running, and Open goes back to today:

```bash
slop-meter --date 2026-12-21
```

## What counts

- **MRs:** everything you authored that was merged, promotions included.
- **Lines:** added plus deleted, without lockfiles, vendored, generated, snapshot and fixture files, or `env/*` and `build/*` promotions.
- **Weeks** start on Sunday.

## How it works

- The menu bar process calls `glab` or `gh` every 10 minutes and keeps the history in one JSON file. It never reads your token.
- The first start fetches the last 30 days, then works back to about 400 days with pauses in between.
- The window is a separate process that gets the history over a pipe and exits when closed, so no webview stays in memory.

| File | |
|---|---|
| `src/forge.rs` | what counts as a line, and what GitLab and GitHub share |
| `src/gitlab.rs`, `src/github.rs` | the queries |
| `src/sync.rs` | when to fetch |
| `src/stats.rs` | days, weeks and months |
| `src/city.rs`, `src/ui.rs`, `src/style.css` | the page |
| `src/agent.rs`, `src/window.rs` | the two processes |
| `src/mock.rs` | made-up data for `--mock` |
| `src/platform.rs` | everything specific to one operating system |

## Development

- `cargo make` checks formatting, clippy and tests, like CI. Install it with `cargo install cargo-make`.
- `cargo make bundle-mac`, `bundle-linux` and `bundle-windows` write packages to `dist`. Linux can build all three; it needs `clang`, `llvm` and `apple-codesign` for the Mac app, `cargo-xwin` for Windows and `cargo-deb` for the `.deb`.
- `cargo run -- --mock` runs the app on made-up data, without a network. Something merges every 10 seconds.
- `cargo run --example render -- page.html` writes the page as static HTML with the same made-up data. Add a `history.json` to use real data, and a date for another day.
- `SLOP_METER_DATA_DIR` moves the data folder.
