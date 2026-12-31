//! Keeps the store up to date without bursts of requests.

use std::cmp::Reverse;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};

use crate::commits::{self, Commit};
use crate::forge::{Details, Forge, Page, Problem};
use crate::stats::Mr;
use crate::store::Store;

const INTERVAL_SECS: i64 = 10 * 60;
const GROUP_INTERVAL_SECS: i64 = 30 * 60;
const JITTER_SECS: i64 = 60;
/// How often to look again while the user has to install something or log in.
const SETUP_SECS: i64 = 60;
const MAX_BACKOFF_SECS: i64 = 60 * 60;
const OVERLAP: SignedDuration = SignedDuration::from_hours(24);
/// How far back, and how often, to look for repositories that moved.
const MOVES: SignedDuration = SignedDuration::from_hours(31 * 24);
const MOVES_SECS: i64 = 24 * 60 * 60;
const HISTORY: SignedDuration = SignedDuration::from_hours(400 * 24);
/// Enough for the longest month and the week that it started in.
const GROUP_HISTORY: SignedDuration = SignedDuration::from_hours(40 * 24);
/// Pause between the pages of one sync.
const PAGE_PAUSE: Duration = Duration::from_secs(3);
/// How many commits to read between two saves, and at most in one sync.
const COMMIT_BATCH: usize = 10;
const MOST_COMMITS: usize = 60;
/// Pause between history windows.
const BACKFILL_SECS: i64 = 15;
/// The thread's timer stops while the Mac sleeps, so due times are checked against the clock this often.
const TICK: Duration = Duration::from_secs(20);

type Fetch<'a> = dyn Fn(Timestamp, Timestamp, Option<&str>) -> Result<Page, Problem> + 'a;

/// What to fetch, and how often.
pub struct Plan {
    forge: Forge,
    /// Whose merges. Empty for the user's own.
    groups: Vec<String>,
    details: Details,
    /// How much to ask for at once.
    window: SignedDuration,
    history: SignedDuration,
    interval_secs: i64,
    /// Set when other groups replace these. From then on nothing is fetched, saved or published.
    stop: Arc<AtomicBool>,
}

impl Plan {
    pub fn mine(forge: Forge, details: Details) -> Self {
        Plan {
            forge,
            groups: Vec::new(),
            details,
            window: forge.window(),
            history: HISTORY,
            interval_secs: INTERVAL_SECS,
            stop: Arc::default(),
        }
    }

    /// Everyone's merges in `groups`.
    pub fn groups(forge: Forge, groups: Vec<String>, stop: Arc<AtomicBool>) -> Self {
        Plan {
            forge,
            groups,
            details: Details { authors: true },
            window: forge.group_window(),
            history: GROUP_HISTORY,
            interval_secs: GROUP_INTERVAL_SECS,
            stop,
        }
    }
}

/// Goes through the pages of one group after the other. The cursor is the group's index and its own cursor.
fn group_page(
    groups: &[String],
    cursor: Option<&str>,
    fetch: impl Fn(Option<&str>, Option<&str>) -> Result<Page, Problem>,
) -> Result<Page, Problem> {
    if groups.is_empty() {
        return fetch(None, cursor);
    }
    let (index, cursor) = cursor.and_then(|c| c.split_once(' ')).unwrap_or(("0", ""));
    let index: usize = index.parse().unwrap_or(0);
    let cursor = Some(cursor).filter(|c| !c.is_empty());
    let mut page = fetch(groups.get(index).map(String::as_str), cursor)?;
    page.next = match page.next {
        Some(next) => Some(format!("{index} {next}")),
        None => (index + 1 < groups.len()).then(|| format!("{} ", index + 1)),
    };
    Ok(page)
}

/// Runs until `refresh` disconnects. A message on it asks for a sync now.
pub fn run(plan: Plan, path: PathBuf, refresh: Receiver<()>, publish: impl Fn(&Store)) {
    let forge = plan.forge;
    let mut store = Store::load(&path);
    publish(&store);
    let mut failures = 0;
    let mut due = Timestamp::now().as_second();
    loop {
        let now = Timestamp::now();
        if now.as_second() >= due {
            let save = |store: &Store| {
                if plan.stop.load(Relaxed) {
                    return;
                }
                if let Err(e) = store.save(&path) {
                    eprintln!("couldn't save {}: {e}", path.display());
                }
                publish(store);
            };
            let pause = || std::thread::sleep(PAGE_PAUSE);
            let result = forge.host().and_then(|host| {
                store.set_source(&host, &plan.groups, plan.details);
                let fetch = |after: Timestamp, before: Timestamp, cursor: Option<&str>| {
                    if plan.stop.load(Relaxed) {
                        return Err("stopped".to_string().into());
                    }
                    group_page(&plan.groups, cursor, |group, cursor| {
                        forge.fetch_page(&host, group, after, before, cursor, plan.details)
                    })
                };
                let merges = step(&mut store, now, &plan, &fetch, &pause, &save)?;
                if forge != Forge::GitHub || !plan.groups.is_empty() {
                    return Ok(merges);
                }
                let list = |from, to| commits::list(from, to, &pause);
                let commits = step_commits(&mut store, now, &list, &commits::read, &pause, &save)?;
                Ok(match merges {
                    Step::MoreHistory => merges,
                    Step::UpToDate => commits,
                })
            });
            failures = if result.is_ok() { 0 } else { failures + 1 };
            store.problem = result.as_ref().err().cloned();
            save(&store);
            due = Timestamp::now().as_second()
                + delay(
                    &result,
                    plan.interval_secs,
                    failures,
                    now.subsec_nanosecond(),
                );
        }
        match refresh.recv_timeout(TICK) {
            Ok(()) => due = 0,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn delay(result: &Result<Step, Problem>, interval_secs: i64, failures: u32, seed: i32) -> i64 {
    match result {
        Ok(Step::MoreHistory) => BACKFILL_SECS,
        Ok(Step::UpToDate) => interval_secs + i64::from(seed.unsigned_abs()) % JITTER_SECS,
        // Soon after the user fixes it, the city should fill up.
        Err(Problem::NoCli | Problem::LoggedOut) => SETUP_SECS,
        Err(Problem::Other(_)) => (60 << failures.saturating_sub(1).min(6)).min(MAX_BACKOFF_SECS),
    }
}

#[derive(Debug, PartialEq)]
enum Step {
    MoreHistory,
    UpToDate,
}

/// Fetches what is new if that is due, otherwise one more window of history.
fn step(
    store: &mut Store,
    now: Timestamp,
    plan: &Plan,
    fetch: &Fetch,
    pause: &dyn Fn(),
    save: &dyn Fn(&Store),
) -> Result<Step, Problem> {
    let now_s = now.as_second();
    let window = plan.window;
    let oldest = now - plan.history;
    let fresh = store
        .synced_to
        .is_some_and(|s| now_s - s < plan.interval_secs / 2);
    if !fresh || store.covered_from.is_none() {
        // Reading a month of whole groups again would be too much.
        let check_moves =
            plan.groups.is_empty() && store.moves_checked.is_none_or(|c| now_s - c >= MOVES_SECS);
        let from = match store.synced_to {
            Some(s) => {
                let from = Timestamp::from_second(s).map_err(|e| e.to_string())? - OVERLAP;
                if check_moves {
                    from.min(now - MOVES)
                } else {
                    from
                }
            }
            None => now - window,
        };
        let mut start = from;
        while !check_moves && now.duration_since(start) > window {
            fetch_range(store, start, start + window, fetch, pause, save)?;
            start += window;
            pause();
        }
        fetch_range(store, start, now, fetch, pause, save)?;
        store.synced_to = Some(now_s);
        if check_moves {
            store.moves_checked = Some(now_s);
        }
        store.covered_from.get_or_insert(from.as_second());
    } else if let Some(covered) = store.covered_from.filter(|c| *c > oldest.as_second()) {
        let to = Timestamp::from_second(covered).map_err(|e| e.to_string())?;
        fetch_range(store, to - window, to, fetch, pause, &|_| {})?;
        store.covered_from = Some((to - window).as_second());
    }
    if !plan.groups.is_empty() {
        store.forget_before(oldest.as_second());
    }
    let done = store.covered_from.is_some_and(|c| c <= oldest.as_second());
    Ok(if done {
        Step::UpToDate
    } else {
        Step::MoreHistory
    })
}

/// Reads the commits that went straight to a default branch, the latest ones first.
/// Each has to be read on its own, so known ones aren't read again.
fn step_commits(
    store: &mut Store,
    now: Timestamp,
    list: &dyn Fn(Timestamp, Timestamp) -> Result<Vec<Commit>, Problem>,
    read: &dyn Fn(&Commit) -> Result<Option<Mr>, Problem>,
    pause: &dyn Fn(),
    save: &dyn Fn(&Store),
) -> Result<Step, Problem> {
    let from = match store.commits_synced_to {
        Some(s) if now.as_second() - s < INTERVAL_SECS / 2 => return Ok(Step::UpToDate),
        Some(s) => Timestamp::from_second(s).map_err(|e| e.to_string())? - OVERLAP,
        None => now - HISTORY,
    };
    let mut listed = list(from, now)?;
    listed.sort_by_key(|c| Reverse(c.time));
    store.keep_commits(
        from.as_second(),
        &listed.iter().map(|c| c.sha.as_str()).collect(),
    );
    listed.retain(|c| !store.has_commit(&c.sha));
    for batch in listed[..listed.len().min(MOST_COMMITS)].chunks(COMMIT_BATCH) {
        for commit in batch {
            store.merge(read(commit)?.into_iter().collect());
        }
        save(store);
        pause();
    }
    if listed.len() > MOST_COMMITS {
        return Ok(Step::MoreHistory);
    }
    store.commits_synced_to = Some(now.as_second());
    Ok(Step::UpToDate)
}

fn fetch_range(
    store: &mut Store,
    from: Timestamp,
    to: Timestamp,
    fetch: &Fetch,
    pause: &dyn Fn(),
    save: &dyn Fn(&Store),
) -> Result<(), Problem> {
    let mut cursor = None;
    loop {
        let page = fetch(from, to, cursor.as_deref())?;
        store.merge(page.mrs);
        cursor = page.next;
        if cursor.is_none() {
            return Ok(());
        }
        save(store);
        pause();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const WINDOW: SignedDuration = SignedDuration::from_hours(30 * 24);

    fn plan() -> Plan {
        Plan::mine(Forge::GitLab, Details::default())
    }

    fn now() -> Timestamp {
        "2026-12-22T08:44:00Z".parse().unwrap()
    }
    fn mr(iid: u64) -> Mr {
        Mr {
            repo_id: "1".into(),
            repo: "a/b".into(),
            iid,
            merged_at: iid as i64,
            added: 1,
            ..Default::default()
        }
    }

    #[test]
    fn first_sync_then_history_until_complete() {
        let mut store = Store::default();
        let calls = RefCell::new(Vec::new());
        let fetch = |a: Timestamp, b: Timestamp, _: Option<&str>| {
            calls.borrow_mut().push((a, b));
            Ok(Page {
                mrs: vec![],
                next: None,
            })
        };
        while step(&mut store, now(), &plan(), &fetch, &|| {}, &|_| {}).unwrap()
            == Step::MoreHistory
        {}
        let calls = calls.into_inner();
        assert_eq!(calls[0], (now() - WINDOW, now()));
        assert!(
            calls.windows(2).all(|w| w[1].1 == w[0].0),
            "windows must be contiguous"
        );
        assert_eq!(calls.len(), 14);
    }

    #[test]
    fn looks_for_moved_repositories_once_a_day() {
        let mut store = Store::default();
        let calls = RefCell::new(Vec::new());
        let fetch = |from: Timestamp, to: Timestamp, _: Option<&str>| {
            calls.borrow_mut().push(to.duration_since(from));
            Ok(Page {
                mrs: vec![],
                next: None,
            })
        };
        let hour = SignedDuration::from_hours(1);
        for hours in [0, 1, 24, 25] {
            let now = now() + hour * hours;
            step(&mut store, now, &plan(), &fetch, &|| {}, &|_| {}).unwrap();
        }
        assert_eq!(
            calls.into_inner(),
            [WINDOW, OVERLAP + hour, MOVES, OVERLAP + hour]
        );
    }

    #[test]
    fn a_failed_page_leaves_the_sync_point_alone() {
        let mut store = Store::default();
        (store.synced_to, store.covered_from) = (Some(0), Some(0));
        let fetch = |_: Timestamp, _: Timestamp, cursor: Option<&str>| match cursor {
            None => Ok(Page {
                mrs: vec![mr(1)],
                next: Some("2".into()),
            }),
            Some(_) => Err(Problem::Other("boom".into())),
        };
        assert!(step(&mut store, now(), &plan(), &fetch, &|| {}, &|_| {}).is_err());
        assert_eq!(store.synced_to, Some(0));
        assert_eq!(store.mrs.len(), 1);
    }

    #[test]
    fn groups_are_read_one_after_the_other() {
        let groups = ["a", "b"].map(String::from);
        let mut seen = Vec::new();
        let mut cursor = None;
        loop {
            let page = group_page(&groups, cursor.as_deref(), |group, inner| {
                Ok(Page {
                    mrs: vec![],
                    next: (group == Some("a") && inner.is_none()).then(|| "x y".into()),
                })
            });
            seen.push(cursor);
            cursor = page.unwrap().next;
            if cursor.is_none() {
                break;
            }
        }
        let seen: Vec<_> = seen.iter().map(Option::as_deref).collect();
        assert_eq!(seen, [None, Some("0 x y"), Some("1 ")]);
    }

    #[test]
    fn groups_keep_forty_days_and_catch_up_in_windows() {
        let plan = Plan::groups(Forge::GitLab, vec!["a".into()], Arc::default());
        let mut store = Store::default();
        store.merge(vec![mr(1)]);
        let calls = RefCell::new(Vec::new());
        let fetch = |from: Timestamp, to: Timestamp, _: Option<&str>| {
            calls.borrow_mut().push(to.duration_since(from));
            Ok(Page {
                mrs: vec![],
                next: None,
            })
        };
        while step(&mut store, now(), &plan, &fetch, &|| {}, &|_| {}).unwrap() == Step::MoreHistory
        {
        }
        assert_eq!(calls.take(), [plan.window; 8]);
        assert!(store.mrs.is_empty());
        let later = now() + plan.window;
        step(&mut store, later, &plan, &fetch, &|| {}, &|_| {}).unwrap();
        assert_eq!(calls.take(), [plan.window, OVERLAP]);
        assert_eq!(
            store.covered_from,
            Some((later - GROUP_HISTORY).as_second())
        );
    }

    #[test]
    fn commits_are_read_once_and_leave_with_a_rebase() {
        let commit = |sha: &str, minutes: i64| Commit {
            repo_id: "1".into(),
            repo: "a/b".into(),
            sha: sha.into(),
            time: (now() - SignedDuration::from_mins(minutes)).as_second(),
        };
        let on_branch = RefCell::new(
            (0..70)
                .map(|i| commit(&i.to_string(), i))
                .collect::<Vec<_>>(),
        );
        let read = RefCell::new(Vec::new());
        let sync = |store: &mut Store, minutes: i64| {
            let now = now() + SignedDuration::from_mins(minutes);
            let list = |_, _| Ok(on_branch.borrow().clone());
            let detail = |c: &Commit| {
                read.borrow_mut().push(c.sha.clone());
                Ok(Some(Mr {
                    repo_id: c.repo_id.clone(),
                    repo: c.repo.clone(),
                    merged_at: c.time,
                    commit: Some(c.sha.clone()),
                    ..Default::default()
                }))
            };
            step_commits(store, now, &list, &detail, &|| {}, &|_| {}).unwrap()
        };
        let mut store = Store::default();
        store.merge(vec![mr(1)]);
        assert_eq!(sync(&mut store, 0), Step::MoreHistory);
        assert_eq!(read.borrow()[..2], ["0", "1"]);
        assert_eq!(sync(&mut store, 1), Step::UpToDate);
        assert_eq!((read.borrow().len(), store.mrs.len()), (70, 71));

        on_branch.borrow_mut()[0] = commit("rebased", 0);
        assert_eq!(sync(&mut store, 2), Step::UpToDate);
        assert!(store.has_commit("0"), "it is too early to look again");
        sync(&mut store, 20);
        assert_eq!((read.borrow().len(), store.mrs.len()), (71, 71));
        assert!(store.has_commit("rebased") && !store.has_commit("0"));
        assert!(store.mrs.iter().any(Mr::is_merge));
    }

    #[test]
    fn errors_back_off_up_to_an_hour() {
        let secs = |n| delay(&Err(Problem::Other(String::new())), 600, n, 0);
        assert_eq!([secs(1), secs(2), secs(3), secs(9)], [60, 120, 240, 3600]);
        assert_eq!(delay(&Err(Problem::LoggedOut), 600, 9, 0), SETUP_SECS);
    }
}
