# Instructions for agents

The README's Development section has the commands. Run `cargo make` before you commit.

## Release notes

`CHANGELOG.md` is for the people who use the app. After an update, the window shows its new sections under "What's new", and the GitHub release has the same text.

### With every change

If users will notice the change, add it to `## Unreleased` at the top, in the same commit. Create that section if it isn't there. Leave out refactoring, tests, CI and documentation.

- Write one bullet per change, on one line: `- **Topic:** what is different now.` Start fixes with `**Fixed:**` and removals with `**Removed:**`.
- Say what people see or can do, in plain words, not how the code does it. One or two short sentences are enough.
- For an experiment, end with its setting: ``Turn it on with `ghost_town`.``
- If something happens by itself after the update, such as fetching the history again, say so.
- Compare with the last release, not with the last commit. When you change something that is still unreleased, edit its bullet instead of adding one. If it is gone again, remove the bullet.
- Use only bold text and `code`. The window can't show links, nested lists, more headings or text outside bullets.
- The repository is public: no names of companies, internal projects or people.

Good: `- **Fixed:** people and markers no longer show through the buildings in front of them.`

Bad: `- Refactor Scene to draw markers inside each building's group (#12)`

### With a release

Only release when you are asked to.

1. Compare `git log` since the last tag with `## Unreleased`, and add what is missing.
2. Replace the heading with the version and today's date: `## 1.2.3 - 2026-12-31`. Versions go from new to old.
3. Set the same version in `Cargo.toml` and `Cargo.lock`.
4. Run `cargo make`. The tests fail if the version has no section or the window can't show something. The release workflow doesn't run them.
5. Commit, push `main`, then push the tag, like `v1.2.3`.

Don't change the sections of released versions, except to correct a mistake, and never move a released tag.
