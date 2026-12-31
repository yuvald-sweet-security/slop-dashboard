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

The app looks for a newer release on GitHub twice a day. When there is one, the menu and the window link to it; nothing is installed by itself. Check for Updates in the menu looks right away. After an update, the window shows once what is new. [CHANGELOG.md](CHANGELOG.md) has every release.

Closing the window leaves the app in the menu bar. Its menu has Open, Sync Now, Check for Updates, Start at Login, Protect OLED Screen, Use My Location for Weather and Quit.

Protect OLED Screen lowers the risk of burn-in: the picture moves by a few pixels every two minutes, and dims after ten minutes without mouse or keyboard input in the window.

It always rains in Slop city, unless you give it real weather. There are two ways:

- Name a city in `config.toml`, like `city = "London"`. This wins over the menu.
- Turn on Use My Location for Weather in the menu. The system asks whether the app may use your location. On Linux this needs GeoClue.

Only then does the app contact [Open-Meteo](https://open-meteo.com), which provides the weather data (CC BY 4.0). It sends the city's name or your coordinates, rounded to about 10 km.

To look at another day, pass its date. This also works while the app is running, and Open goes back to today:

```bash
slop-meter --date 2026-12-21
```

## The city

- **Weeks and months:** click one to see its whole city, and again to go back.
- **Open work:** your open MRs or PRs stand on the roofs, and in a list below the city: a new floor is a draft, cranes are open, a light means that checks are running, and flames that they failed. A fire truck comes when they pass again. A repository with open work has a building even without a merge. It only appears in your own city, not on past dates. The app asks for your 30 most recently updated open MRs or PRs every two minutes while the window is open, and saves nothing.
- **Demolition crew:** a wrecking ball swings on a building whose open MR or PR has at least 250 net deletions, until it is merged or closed. Click it to open the MR or PR.
- **Goals:** daily, monthly and lasting ones, behind the trophy button. Reaching one sets off fireworks. Monthly goals unlock building skins. The 20 lasting goals count your last 400 days, are reached once and for all, and unlock hats and scarves for the buildings, other cranes, wrecking balls and cars, something for the top of the tower, and plants for empty lots. Choose what to wear below the goals: one of each kind. Roofs with open work or a person on them stay without a hat.
- **Cinema:** replay the day, week or month merge by merge, behind the play button, and save it as a GIF in your home folder. The GIF has dates and totals, but no names of repositories or people.
- **Ad plane:** every two minutes, a plane tows an ad over the city. Some ads name people from your team or company by their full names, also over your own city: anyone who merged something in the last 40 days can run for president, and those who merged the most lines in the last week get their slop advertised. The app asks the forge for these names while the window is open and doesn't store them. Without a team or company, only the other ads fly. The plane stays on the ground if your system is set to reduce motion.
- **Day and night:** the sky follows your clock: dawn from 5:00, day from 7:00, dusk from 17:00, night from 19:00.

## Team and company

Click Team or Company at the top of the window to see the city of everyone's merges there. The first time, the app asks which groups make it up, and lists the GitLab groups or GitHub organizations that you are in. You can also type others: subgroups like `group/subgroup`, and single repositories on GitHub. Click the selected one again to change its groups.

The app saves the answer at the top of `config.toml`, where you can also write it yourself:

```toml
team = ["my-group"]
company = ["my-group", "another-group"]
```

- **League:** whoever merged the most in a repository, in the period that the city shows, stands on its roof, and the podium button opens this week's standings.
- **Hall of Fame:** monthly statues for the winners. The question mark explains the awards. The selected month is provisional. The app records winners in `hall-of-fame.json` only when it has the entire previous month, so months from before you set up the groups can't be added. To remove past awards, quit and delete that file.

In the league, a district's score is its merges per person. Tourist is for the most repositories, Diplomat for the most districts and Janitor for the most lines deleted on balance. Anti Slopper goes to the author with the fewest total added and deleted lines across their merges for the period. At least one credited merge is required, even if it counts for zero lines. Ties share the award. Bots take part too. The logins stay in `everyone.json` on your computer, next to the merges.

To do this, the app fetches who opened each MR or PR in your groups, but never for your own city. The data covers the last 40 days and is updated every half hour. The first time, it can take several minutes to arrive.

## On your phone

The app can also serve the city as a web page. Quit it, then start it again with `--serve`:

```bash
# macOS
"/Applications/Slop Meter.app/Contents/MacOS/slop-meter" --serve --lan
```

```bash
# Linux and Windows
slop-meter --serve --lan
```

It prints a link and a QR code. Scan it with a phone in the same network. The page updates by itself and connects again after the phone slept. On a small screen it shows the city without the tower.

| | |
|---|---|
| `--serve` | Serves the page next to the menu bar app, but only to this computer. |
| `--lan` | Lets other devices connect. |
| `--headless` | Only syncs and serves, without a menu bar icon or a window. |
| `--port 8000` | Uses another port than 7567, or 7568 with `--github`. |
| `--url https://slop.example.com` | The address behind a reverse proxy. The proxy has to pass on the `Host` header and websockets. |

- **The link is a secret.** Whoever has it sees what you see and can change your groups and teams. Your `glab` or `gh` login never leaves the computer. The link stays the same after a restart. To make it invalid, delete `server-key` in the data folder (for GitHub, in `github` inside it) and start the app again.
- **`--lan` is plain HTTP,** so others in the same network could read along. Only use it in a network that you trust or through a VPN like Tailscale, or put a proxy with HTTPS in front and use `--url` instead.
- The computer has to be awake, and its time zone decides when a day starts.

| | Data folder |
|---|---|
| macOS | `~/Library/Application Support/Slop Meter` |
| Linux | `~/.local/share/slop-meter` |
| Windows | `%LOCALAPPDATA%\Slop Meter` |

### On a server

A build without the desktop app needs neither WebKitGTK nor GTK:

```bash
cargo install --locked --no-default-features --git https://github.com/yuvald-sweet-security/slop-dashboard.git
```

Log in to `glab` or `gh` there, then run:

```bash
slop-meter --serve --headless --lan
```

It keeps its own history and settings, and shows the merges of that one login.

## Experiments

These features are off unless you turn them on at the end of `config.toml`. Quit the app and start it again after a change. This turns on all of them:

```toml
[experiments]
ghost_town = true
district_wars = true
team_management = true
company_hq = true
developer_profiles = true
```

| | |
|---|---|
| `ghost_town` | Shows up to five abandoned repositories as crumbling buildings: those where you merged the most, in the selected scope, among the ones that nobody changed for 7 to 90 days. Merges and commits to the default branch by anyone count as changes. The longer ago the last one was, the less is left. The more you merged there, the taller the building was. They only take free lots, and repositories with open work or a merge in the selected period keep a normal building. While the window is open, the app asks the forge about up to 40 of your quiet repositories every 6 hours. |
| `district_wars` | Open Company → District Wars. Each weekly district starts with one tile while space remains. Remaining tiles go to the highest merges per active author divided by one plus tiles held. Click a territory or district to inspect its score. |
| `team_management` | Open Company → Teams to rename groups, create local teams, assign contributors or exclude them. Suggestions require at least five cached company merges and 80% in one group. The most specific matching group wins. Company groups that you add later become teams too, except ones that you removed here. Save teams to apply edits. Only confirmed contributors count toward Company League team scores and District Wars, across all company repositories. Individual awards and the Team scope retain their original rules. The app keeps names and assignments in a local teams JSON file per forge and host. |
| `company_hq` | Includes team management and replaces the Company tower with clickable team floors. Select a floor to review its roster. Enable District Wars separately for its floor. |
| `developer_profiles` | Use Profiles or click a rooftop resident in Team or Company to compare monthly cities and weekly totals.  |

When everything is inside one group, every repository gets a color. With more than ten, colors repeat, but never next to each other.

To compare with and without, `slop-meter --mock` uses the same settings on made-up data and runs next to the real app.

## What counts

- **MRs and PRs:** everything you authored that was merged, promotions included. The team and company cities count everyone's.
- **Lines:** added plus deleted, without lockfiles, vendored, generated, snapshot and fixture files, or promotions from the default branch or `env/stg`. An MR or PR with a merge commit among its latest 100 commits counts as one without lines, because the merge brings in work from elsewhere.
- **Direct commits (GitHub only):** your own commits that went to a default branch without a PR add their lines, but don't count as PRs. They have no window in the tower, and goals about merges ignore them. Merge commits and commits in forks don't count, and neither do direct commits in the team and company cities. The app reads each of these commits once.
- **Building heights** are on a logarithmic scale.
- **Weeks** start on Sunday.

## How it works

- The menu bar process calls `glab` or `gh` every 10 minutes and keeps the history in one JSON file. It never reads your token.
- The first start fetches the last 30 days, then works back to about 400 days with pauses in between.
- The window is a separate process that gets the history over a pipe and exits when closed, so no webview stays in memory.
- With `--serve`, the page runs on the computer, and the browser only gets its changes over a websocket ([Dioxus LiveView](https://dioxuslabs.com)).

| File | |
|---|---|
| `src/forge.rs` | what counts as a line, and what GitLab and GitHub share |
| `src/gitlab.rs`, `src/github.rs` | the queries |
| `src/commits.rs` | commits on GitHub without a PR |
| `src/config.rs` | the config file |
| `src/weather.rs`, `src/location.rs` | the weather, and where to take it from |
| `src/setup.rs` | what to do when the tool is missing or not logged in |
| `src/sync.rs` | when to fetch |
| `src/sites.rs` | open MRs and PRs |
| `src/league.rs` | the standings |
| `src/goals.rs`, `src/career.rs` | daily and monthly goals with their skins, and lasting ones |
| `src/wardrobe.rs`, `src/ui/wardrobe.rs` | what the lasting goals unlock, and how it looks |
| `src/stats.rs` | days, weeks and months |
| `src/cinema.rs` | the replay and the GIF |
| `src/city.rs`, `src/ui.rs`, `src/ui/`, `src/style.css`, `src/idle.js` | the page |
| `src/engine.rs` | what the menu bar app and the server share |
| `src/agent.rs`, `src/window.rs` | the two processes of the desktop app |
| `src/feed.rs`, `src/host.rs` | how data gets to the page, in the window and on the server |
| `src/server.rs`, `src/client.js`, `src/phone.css` | the server, and what only browsers get |
| `src/update.rs` | the check for a newer version |
| `src/changelog.rs` | what is new after an update |
| `src/mock.rs` | made-up data for `--mock` |
| `src/platform.rs` | everything specific to one operating system |

## Development

- `cargo make` checks formatting, clippy and tests, like CI. Install it with `cargo install cargo-make`.
- `cargo make bundle-mac`, `bundle-linux` and `bundle-windows` write packages to `dist`. Linux can build all three; it needs `clang`, `llvm` and `apple-codesign` for the Mac app, `cargo-xwin` for Windows and `cargo-deb` for the `.deb`.
- `cargo run -- --mock` runs the app on made-up data, without a network. Something merges every 10 seconds.
- `cargo run --example render -- page.html` writes the page as static HTML with the same made-up data. Add a `history.json` to use real data, and a date for another day.
- Add what users will notice to Unreleased in `CHANGELOG.md`. To release, put the new version and the date there instead, like `## 1.2.3 - 2026-12-31`. The window and the GitHub release show that section, and the tests fail without it.
- `SLOP_METER_DATA_DIR` moves the data folder.

## License

[MIT](LICENSE)

### Sharing a local roster

With `team_management = true` and company groups configured, open Company → Teams and save once. Quit the app. The forge data folder contains a `teams-<hex-encoded-host>.json` file for each saved host. Share only that file with trusted colleagues. It contains team names, account logins, assignments and exclusions.

To load a shared roster, save once on the receiving computer and quit the app. Back up the matching host file, then replace its contents with the shared JSON, keeping the local filename. Reopen the app and check Company → Teams. This replaces all assignments for that host. Future edits stay on each computer.
