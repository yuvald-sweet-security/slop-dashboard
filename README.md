# Slop meter

How much slop did you merge today? A menu bar app for macOS, Windows and Linux that shows your merged MRs or PRs and changed lines across every project on GitLab or GitHub.

Each repository is a building that grows with the lines you changed. Every lit window in the tower is a merged MR or PR.

![Slop city: repositories as buildings next to the tower of merged PRs, with made-up data](packaging/screenshot.png)

## Install

| | Download |
|---|---|
| macOS (Apple silicon) | [slop-meter-mac.zip](https://github.com/yuvald-sweet-security/slop-dashboard/releases/latest/download/slop-meter-mac.zip) |
| Windows (x86-64) | [slop-meter-x86_64.exe](https://github.com/yuvald-sweet-security/slop-dashboard/releases/latest/download/slop-meter-x86_64.exe) |
| Windows (ARM) | [slop-meter-arm64.exe](https://github.com/yuvald-sweet-security/slop-dashboard/releases/latest/download/slop-meter-arm64.exe) |
| Arch Linux (x86-64) | [slop-meter-x86_64.pkg.tar.zst](https://github.com/yuvald-sweet-security/slop-dashboard/releases/latest/download/slop-meter-x86_64.pkg.tar.zst) |
| Debian and Ubuntu (x86-64) | [slop-meter-amd64.deb](https://github.com/yuvald-sweet-security/slop-dashboard/releases/latest/download/slop-meter-amd64.deb) |

The app isn't signed with a paid developer certificate, so macOS and Windows warn about browser downloads. On macOS, allow it under System Settings → Privacy & Security → Open Anyway. On Windows, choose More info → Run anyway.

Or download and start it with one line:

```bash
# macOS
curl -LO https://github.com/yuvald-sweet-security/slop-dashboard/releases/latest/download/slop-meter-mac.zip && unzip -q slop-meter-mac.zip && open "Slop Meter.app"
```

```powershell
# Windows (x86-64)
Invoke-WebRequest https://github.com/yuvald-sweet-security/slop-dashboard/releases/latest/download/slop-meter-x86_64.exe -OutFile slop-meter-x86_64.exe; .\slop-meter-x86_64.exe
```

```powershell
# Windows (ARM)
Invoke-WebRequest https://github.com/yuvald-sweet-security/slop-dashboard/releases/latest/download/slop-meter-arm64.exe -OutFile slop-meter-arm64.exe; .\slop-meter-arm64.exe
```

```bash
# Arch Linux
wget https://github.com/yuvald-sweet-security/slop-dashboard/releases/latest/download/slop-meter-x86_64.pkg.tar.zst && sudo pacman -U slop-meter-x86_64.pkg.tar.zst
```

```bash
# Debian and Ubuntu
wget https://github.com/yuvald-sweet-security/slop-dashboard/releases/latest/download/slop-meter-amd64.deb && sudo apt install ./slop-meter-amd64.deb
```

To build it yourself, with Rust and, on Linux, the development packages of WebKitGTK 4.1, GTK 3 and libayatana-appindicator:

```bash
cargo install --locked --git https://github.com/yuvald-sweet-security/slop-dashboard.git
```

## Use

The app reads your merges through a command-line tool that you have to be logged in to:

| | Tool | Log in |
|---|---|---|
| `slop-meter --gitlab` (the default) | [`glab`](https://gitlab.com/gitlab-org/cli) | `glab auth login` |
| `slop-meter --github` | [`gh`](https://cli.github.com) | `gh auth login` |

If the tool is missing or not logged in, the window says what to do and tries again every minute.

GitLab mode uses `glab`'s default server. To change it, run `glab config set -g host gitlab.example.com`. Both modes can run at the same time, each with its own menu bar icon.

To make GitHub the default, put this in `config.toml`. `--gitlab` and `--github` still win over it:

```toml
forge = "github"
```

| | Config file |
|---|---|
| macOS | `~/Library/Application Support/Slop Meter/config.toml` |
| Linux | `~/.config/slop-meter/config.toml` |
| Windows | `%APPDATA%\Slop Meter\config.toml` |

The Mac app takes the same arguments, for example `open -n "Slop Meter.app" --args --github`.

The app looks for a newer release on GitHub twice a day. When there is one, the menu and the window link to it; nothing is installed by itself.

Closing the window leaves the app in the menu bar. Its menu has Open, Sync Now, Start at Login, Protect OLED Screen and Quit.

Protect OLED Screen lowers the risk of burn-in: the picture moves by a few pixels every two minutes, and dims after ten minutes without mouse or keyboard input in the window.

To look at another day, pass its date. This also works while the app is running, and Open goes back to today:

```bash
slop-meter --date 2026-12-21
```

## What counts

- **MRs and PRs:** everything you authored that was merged, promotions included.
- **Lines:** added plus deleted, without lockfiles, vendored, generated, snapshot and fixture files, or `env/*` and `build/*` promotions.
- **Building heights** are on a logarithmic scale.
- **Weeks** start on Sunday.

## How it works

- The menu bar process calls `glab` or `gh` every 10 minutes and keeps the history in one JSON file. It never reads your token.
- The first start fetches the last 30 days, then works back to about 400 days with pauses in between.
- The window is a separate process that gets the history over a pipe and exits when closed, so no webview stays in memory.

| File | |
|---|---|
| `src/forge.rs` | what counts as a line, and what GitLab and GitHub share |
| `src/gitlab.rs`, `src/github.rs` | the queries |
| `src/config.rs` | the config file |
| `src/setup.rs` | what to do when the tool is missing or not logged in |
| `src/sync.rs` | when to fetch |
| `src/stats.rs` | days, weeks and months |
| `src/city.rs`, `src/ui.rs`, `src/style.css`, `src/idle.js` | the page |
| `src/agent.rs`, `src/window.rs` | the two processes |
| `src/update.rs` | the check for a newer version |
| `src/mock.rs` | made-up data for `--mock` |
| `src/platform.rs` | everything specific to one operating system |

## Development

- `cargo make` checks formatting, clippy and tests, like CI. Install it with `cargo install cargo-make`.
- `cargo make bundle-mac`, `bundle-linux` and `bundle-windows` write packages to `dist`. Linux can build all three; it needs `clang`, `llvm` and `apple-codesign` for the Mac app, `cargo-xwin` for Windows and `cargo-deb` for the `.deb`.
- `cargo run -- --mock` runs the app on made-up data, without a network. Something merges every 10 seconds.
- `cargo run --example render -- page.html` writes the page as static HTML with the same made-up data. Add a `history.json` to use real data, and a date for another day.
- `SLOP_METER_DATA_DIR` moves the data folder.
