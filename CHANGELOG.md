# Changelog

## 0.8.1 - 2026-12-31

- **GitHub:** commits that you push straight to a default branch now count as changed lines, but not as merged PRs. Your history is filled in by itself after the update.

## 0.8.0 - 2026-12-31

- **Goals:** there are 20 new ones to reach once and for all, from three merges in one repository in a day to a million changed lines. Your history counts, so some may be reached right after the update.
- **Rewards:** the new goals unlock hats, scarves, cranes, wrecking balls, cars, tower tops and plants for empty lots. Pick one of each kind behind the trophy button; until then, the city looks as before.
- **On your phone:** start the app with `--serve --lan` and scan the QR code to open the city in your phone's browser. With `--headless` it also runs on a server without a screen.
- **Ghost town:** idle buildings now crumble: first a chipped edge, then more and more, until a shell is left after two months. After 90 days the lot is empty again.
- **Ghost town:** only the five repositories where you merged the most are shown, among those that nobody changed for a week, on free lots at the edge of the city, and the more you merged there, the taller they are. Turn it on with `ghost_town`.
- **Building sizes:** repositories with few changed lines get a proper small building instead of a flat slab.
- **Ad plane:** every two minutes, a plane tows a banner over the city. If you have a team or company, some of the ads name your colleagues.

## 0.7.0 - 2026-12-31

- **Team and Company:** see the city of everyone's merges in your team or company. Click Team or Company at the top and choose your groups; the app lists the ones you are in. It fetches others' merges only after that.
- **League:** the team and company cities now always show who merged the most, on the roofs and behind the podium button. The `league` setting is gone. The app fetches the last 40 days of those merges again if it doesn't have the names yet.
- **Hall of Fame:** monthly statues are now there for everyone with a team or company. The `hall_of_fame` setting is gone. The question mark shows a tooltip, and the window no longer changes its size.
- **First sync:** until the first merges arrive, you watch the city being planned and built instead of looking at empty lots.
- **Fixed:** changing the groups of the team or company no longer throws away the merges that are already there, and the team's are fetched first.
- **Teams:** groups that you add to the company later now show up in a saved Teams list too. If you had removed a team there, it comes back once, and stays away after you remove it again.
- **Config file:** `team` and `company` are no longer experiments and now go at the top of `config.toml`. Old config files keep working.
- **Demolition crew:** wrecking balls on open work that deletes a lot are now there for everyone. The `demolition_crew` setting is gone, and old config files keep working.

## 0.6.1 - 2026-12-31

- **What's new:** after an update, the window shows once what changed.
- **Drafts:** they are a new floor going up on the roof, instead of scaffolds.
- **Hall of Fame:** the question mark explains what each award is for.

## 0.6.0 - 2026-12-31

- **For everyone:** goals, open work on the roofs, the cinema, day and night, and clicking a week or month to see its city are no longer experiments. Their settings are gone, and old config files keep working.
- **Company HQ:** turns the Company tower into a floor for each team. Click a floor to see who is on it. Turn it on with `company_hq`.
- **Teams:** rename groups, create teams and choose who is in them, for the Company league and District Wars. Turn it on with `team_management`.
- **Fixed:** work from `build/*` branches counts its lines again. The app fetches your history once more for this.
- **Fixed:** people and markers no longer show through the buildings in front of them.

## 0.5.0 - 2026-12-31

- **Open work:** a repository with open work has a building even before anything is merged, and drafts look like real scaffolds.
- **Wrecking balls:** they now swing for open work that deletes a lot, and leave once it is merged or closed.
- **Anti Slopper:** a new league award for whoever changed the fewest lines.
- **Removed:** the AI factories.
- **Fixed:** cracks in neon buildings are visible.

## 0.4.0 - 2026-12-30

- **Demolition crew:** wrecking balls for work that deletes a lot. Turn it on with `demolition_crew`.
- **Ghost town:** repositories without merges slowly fall apart. Turn it on with `ghost_town`.
- **Developer profiles:** compare the cities of your teammates. Turn it on with `developer_profiles`.
- **District Wars:** groups fight over the map with their weekly merges. Turn it on with `district_wars`.
- **Hall of Fame:** monthly statues for the winners of each award. Turn it on with `hall_of_fame`.
- **League:** whoever merged the most in a repository stands on its roof, instead of whoever merged last.

## 0.3.0 - 2026-12-29

- **Day and night:** on by default, and the whole page is lighter by day.
- **Cranes:** smaller ones, attached to the side of their building.
- **Colors:** every repository of a team has its own color, and people in the league are easier to tell apart.
- **License:** the app is now under the MIT license.

## 0.2.0 - 2026-12-29

- **On by default:** goals, open work on the roofs and the cinema.
- **Counting:** a merge that brings in work from elsewhere, like a new version of a fork's upstream, no longer counts its lines.

## 0.1.4 - 2026-12-29

- **Open work:** cranes, scaffolds and flames on the roofs show your open work and its checks. Turn it on with `living_city`.
- **Cinema:** replay a day, week or month, and save it as a GIF. Turn it on with `cinema`.
- **League:** standings and awards for the team and company cities. Turn it on with `league`.
- **AI factories:** show which AI tools your merges credit. Turn them on with `ai_factories`.
- **Updates:** the menu has Check for Updates.

## 0.1.3 - 2026-12-28

- **Weather:** the city can have the real weather of a place you name, or of where you are.
- **OLED screens:** Protect OLED Screen in the menu lowers the risk of burn-in.
- **Experiments:** goals with fireworks and building skins, day and night, clickable weeks and months, and team and company cities. Each has its own setting.
- **Fixed:** repositories that move or are renamed keep their merges.

## 0.1.2 - 2026-12-23

- **Setup:** the window says what to do when `glab` or `gh` is missing or not logged in.
- **Updates:** the menu and the window say when a newer version is out.
- **Buildings:** heights are on a logarithmic scale, so one huge merge no longer flattens the rest of the city.

## 0.1.1 - 2026-12-22

- The first release, for macOS, Windows and Linux, with GitLab and GitHub.
