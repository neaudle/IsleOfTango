//! Keeps feedback mode in step with the developers' list of questions without
//! the player doing anything: the game holds its own small Git checkout of
//! that list in the player's data folder, fetches it before showing questions
//! and sends each answer as soon as it is saved.
//!
//! It runs the player's own `git`, with whatever access that already has;
//! the game holds no credentials and nothing of the list is built into it.
//! Someone without access simply gets no questions.
//!
//! An answer is first written to a file beside the checkout and only removed
//! from it once it has been pushed, so an answer given offline, or one that
//! lost a race with another change, is sent on a later try. Each try starts
//! from the list as it is on the server and puts the waiting answers into
//! their rows again, so there is never a merge to resolve.
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Mutex, mpsc},
};

/// A Git address to use instead of the usual ones.
pub(crate) const REPO_ENV: &str = "ISLE_FEEDBACK_REPO";
/// A folder to keep the checkout in instead of the player's data folder.
pub(crate) const HOME_ENV: &str = "ISLE_FEEDBACK_HOME";
const FILE: &str = "FEEDBACK-REQUESTS.md";
const WAITING: &str = "answers-not-sent.txt";
const CHECKOUT: &str = "list";
/// Where the list lives; the same place NORTHSTAR.md names.
const USUAL: [&str; 2] =
    ["https://github.com/neaudle/IsleOfTango-private.git", "git@github.com:neaudle/IsleOfTango-private.git"];
const NEARBY: [&str; 2] = ["IsleOfTango-private", "refs/IsleOfTango-private"];

/// Puts an answer into the list: (file, description cell, answer) gives the
/// new file, or `None` when that question is no longer in it.
pub(crate) type Fill = fn(&str, &str, &str) -> Option<String>;

/// What one round with the server came to.
#[derive(Debug, Default)]
pub(crate) struct Synced {
    /// The list as it now stands here, waiting answers filled in.
    pub file: Option<String>,
    /// Answers that reached the server in this round.
    pub sent: usize,
    /// Answers still waiting on this computer.
    pub kept: usize,
    /// Why the server could not be reached or would not take the answers.
    pub trouble: Option<String>,
}

/// The folder the game keeps its feedback checkout in.
pub(crate) fn home() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(chosen) = var(HOME_ENV) {
        return Some(chosen);
    }
    let base = if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Application Support")
    } else if cfg!(windows) {
        var("APPDATA")?
    } else {
        var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share")))?
    };
    Some(base.join("IsleOfTango").join("feedback"))
}

/// Whether this computer has fetched the list before.
pub(crate) fn known(home: &Path) -> bool {
    home.join(CHECKOUT).join(".git").exists()
}

/// A nearby checkout is a reason to refresh, never a source of addresses.
/// Its origin could contain a password or point to an unrelated server.
pub(crate) fn nearby() -> bool {
    let starts = [std::env::current_dir().ok(), std::env::current_exe().ok()];
    starts.iter().flatten().flat_map(|p| p.ancestors()).any(|folder| {
        NEARBY.iter().any(|name| folder.join(name).join(FILE).is_file())
    })
}

fn plain_address(source: &str) -> bool {
    if source.contains(['?', '#']) || source.chars().any(char::is_control) {
        return false;
    }
    if source.starts_with("file:///") || Path::new(source).is_absolute() {
        return true;
    }
    let address = source.strip_prefix("https://")
        .or_else(|| source.strip_prefix("ssh://git@"))
        .or_else(|| source.strip_prefix("git@"));
    address.is_some_and(|s| !s.is_empty() && !s.contains(['@', '%', ' ', '\\']))
}

pub(crate) fn sources() -> Vec<String> {
    match std::env::var(REPO_ENV).ok().filter(|v| !v.is_empty()) {
        Some(v) => vec![v],
        None => USUAL.iter().map(|s| (*s).to_owned()).collect(),
    }
}

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        // Never stop to ask for a password, and give up on a dead line.
        .args(["-c", "http.lowSpeedLimit=200", "-c", "http.lowSpeedTime=20"])
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .output()
        .map_err(|_| "Git is not installed on this computer".to_owned())?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    // Git diagnostics may repeat credentials, paths or remote output.
    Err("Git could not sync the questions. Check your connection and repository access".to_owned())
}

fn make_home(home: &Path) -> io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.recursive(true).create(home)
}

fn fetch_first(home: &Path, sources: &[String]) -> Result<(), String> {
    make_home(home).map_err(|_| "Cannot make a folder for the questions".to_owned())?;
    let list = home.join(CHECKOUT);
    // Never clean up the player's list path, even after a failed clone.
    // Only a directory created exclusively for this attempt is ours to remove.
    let occupied = "Cannot create the questions checkout: the list path is already in use";
    if std::fs::symlink_metadata(&list).is_ok() {
        return Err(occupied.to_owned());
    }
    let mut why = "No address for the questions".to_owned();
    for source in sources {
        // Top-level files only: the list is a few pages of a large repository.
        for thin in [&["--filter=blob:none", "--sparse"][..], &[]] {
            let name = format!(".list-{:016x}", rand::random::<u64>());
            let staging = home.join(&name);
            std::fs::create_dir(&staging)
                .map_err(|_| "Cannot create a temporary folder for the questions".to_owned())?;
            let mut args = vec!["clone", "--quiet", "--depth", "1"];
            args.extend(thin);
            args.extend(["--", source.as_str(), name.as_str()]);
            match git(home, &args) {
                Ok(_) if staging.join(FILE).is_file() => {
                    if std::fs::symlink_metadata(&list).is_ok() || std::fs::rename(&staging, &list).is_err() {
                        let _ = std::fs::remove_dir_all(&staging);
                        return Err(occupied.to_owned());
                    }
                    return Ok(());
                }
                Ok(_) => why = "The questions are not at that address".to_owned(),
                Err(e) => why = e,
            }
            let _ = std::fs::remove_dir_all(&staging);
        }
    }
    Err(why)
}

type Answers = Vec<(String, String)>;

// The card and the Git worker share the journal. Hold the lock only for
// local edits, never across a fetch or push. Readers see an atomic rename.
static JOURNAL: Mutex<()> = Mutex::new(());

fn waiting(home: &Path) -> io::Result<Answers> {
    let text = match std::fs::read_to_string(home.join(WAITING)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        other => other?,
    };
    let mut lines = text.lines();
    let mut answers = Vec::new();
    while let Some(cell) = lines.next() {
        let answer = lines.next().ok_or(io::ErrorKind::InvalidData)?;
        answers.push((cell.to_owned(), answer.to_owned()));
    }
    Ok(answers)
}

fn edit(home: &Path, change: impl FnOnce(&mut Answers)) -> io::Result<()> {
    let _guard = JOURNAL.lock().unwrap();
    let mut answers = waiting(home)?;
    change(&mut answers);
    let path = home.join(WAITING);
    if answers.is_empty() {
        return std::fs::remove_file(path);
    }
    make_home(home)?;
    let temp = path.with_extension("saving");
    {
        let mut file = std::fs::File::create(&temp)?;
        for (cell, answer) in answers {
            writeln!(file, "{cell}\n{answer}")?;
        }
        file.sync_all()?;
    }
    std::fs::rename(temp, path)
}

fn note(home: &Path, cell: &str, answer: &str) -> io::Result<()> {
    let cell = cell.replace(['\r', '\n'], " ");
    edit(home, |all| {
        all.retain(|(c, _)| *c != cell);
        all.push((cell, answer.replace(['\r', '\n'], " ")));
    })
}

/// One round: fetch the list, put the waiting answers in, send them.
fn sync(home: &Path, sources: &[String], mut fill: impl FnMut(&str, &str, &str) -> Option<String>) -> Synced {
    let list = home.join(CHECKOUT);
    let path = list.join(FILE);
    let Ok(snapshot) = waiting(home) else {
        return Synced { trouble: Some("Cannot read saved answers".to_owned()), ..Synced::default() };
    };
    let invalid_address = || Synced {
        kept: snapshot.len(),
        trouble: Some("Check the feedback repository address and use Git authentication".to_owned()),
        ..Synced::default()
    };
    if !sources.iter().all(|s| plain_address(s)) {
        return invalid_address();
    }
    if !known(home)
        && let Err(why) = fetch_first(home, sources)
    {
        return Synced { kept: snapshot.len(), trouble: Some(why), ..Synced::default() };
    }
    // A separate push URL can send answers somewhere other than the source.
    // Include earlier checkouts made from a GitHub URL without the .git suffix.
    for args in [
        &["remote", "get-url", "--all", "origin"][..],
        &["remote", "get-url", "--all", "--push", "origin"],
    ] {
        let expected = git(&list, args).is_ok_and(|urls| {
            let url = urls.trim_end();
            sources.iter().any(|s| s == url || (USUAL.contains(&s.as_str())
                && s.strip_suffix(".git") == Some(url)))
        });
        if !expected {
            return invalid_address();
        }
    }
    let mut answers = snapshot.clone();
    let mut trouble = None;
    let mut sent = 0;
    for _ in 0..3 {
        if let Err(why) = git(&list, &["fetch", "--quiet", "origin"]).and_then(|_| git(&list, &["reset", "--quiet", "--hard", "@{u}"])) {
            trouble = Some(why);
            break;
        }
        trouble = None;
        let Ok(server) = std::fs::read_to_string(&path) else {
            trouble = Some("The questions are no longer at that address".to_owned());
            break;
        };
        // A question that is gone has been dealt with: its answer goes too.
        let mut file = server.clone();
        answers.retain(|(cell, answer)| fill(&file, cell, answer).map(|next| file = next).is_some());
        if file == server {
            answers.clear();
            break;
        }
        let pushed = std::fs::write(&path, &file)
            .map_err(|_| "Cannot write the answer".to_owned())
            .and_then(|()| {
                let mut args = vec![];
                if git(&list, &["config", "user.email"]).is_err() {
                    args.extend(["-c", "user.name=Isle of Tango player", "-c", "user.email=player@isle-of-tango.invalid"]);
                }
                args.extend(["commit", "--quiet", "-m", "Answer feedback requests from the game", "--", FILE]);
                git(&list, &args)
            })
            .and_then(|_| git(&list, &["push", "--quiet", "origin", "HEAD"]));
        match pushed {
            Ok(_) => {
                sent = answers.len();
                answers.clear();
                break;
            }
            // Someone else changed the list meanwhile: start again from theirs.
            Err(why) => trouble = Some(why),
        }
    }
    // A later save may already have replaced an answer or added another.
    // Acknowledge only the exact entries that this round dealt with.
    if trouble.is_none() && !snapshot.is_empty() {
        let _ = edit(home, |all| all.retain(|pair| !snapshot.contains(pair)));
    }
    // Show what the player answered even while it waits to be sent.
    let mut file = std::fs::read_to_string(&path).ok();
    if let Some(text) = &mut file {
        for (cell, answer) in &answers {
            if let Some(next) = fill(text, cell, answer) {
                *text = next;
            }
        }
    }
    Synced { file, sent, kept: answers.len(), trouble }
}

/// The background worker: Git never holds up a frame.
pub(crate) struct Link {
    home: PathBuf,
    jobs: mpsc::Sender<()>,
    /// Behind a lock only so that the game's resources may hold a link.
    news: Mutex<mpsc::Receiver<Synced>>,
    /// Rounds asked for and not yet reported.
    pub busy: usize,
}

impl Link {
    pub(crate) fn open(home: PathBuf, sources: Vec<String>, fill: Fill) -> Self {
        let (jobs, work) = mpsc::channel();
        let folder = home.clone();
        let (report, news) = mpsc::channel();
        std::thread::spawn(move || {
            for () in work {
                if report.send(sync(&folder, &sources, fill)).is_err() {
                    break;
                }
            }
        });
        Self { home, jobs, news: Mutex::new(news), busy: 0 }
    }

    /// Fetches the list again.
    pub(crate) fn refresh(&mut self) {
        if self.jobs.send(()).is_ok() {
            self.busy += 1;
        }
    }

    /// Sends an answer, keeping it here until it has arrived.
    pub(crate) fn answer(&mut self, cell: &str, answer: &str) -> Result<(), &'static str> {
        note(&self.home, cell, answer).map_err(|_| "Could not save your answer on this computer. Please try again.")?;
        self.refresh();
        Ok(())
    }

    pub(crate) fn poll(&mut self) -> Option<Synced> {
        let synced = self.news.get_mut().ok()?.try_recv().ok()?;
        self.busy = self.busy.saturating_sub(1);
        Some(synced)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const LIST: &str = "| Priority | Date | Description | Feedback |\n| ---: | --- | --- | --- |\n| 1 | d | Rail? | |\n| 2 | d | Night? | |\n";

    /// The game's own row filler.
    fn fill(file: &str, cell: &str, answer: &str) -> Option<String> {
        crate::panel::asked::answered(file, cell, answer)
    }

    pub(crate) fn run(dir: &Path, args: &[&str]) -> String {
        let mut all = vec!["-c", "user.name=T", "-c", "user.email=t@t.invalid"];
        all.extend(args);
        git(dir, &all).unwrap_or_else(|why| panic!("git {args:?}: {why}"))
    }

    /// A server with the list on it, and a developer's checkout of it.
    pub(crate) fn server(name: &str) -> (PathBuf, String, PathBuf) {
        let root = std::env::temp_dir().join(format!("isle-feedback-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        run(&root, &["init", "--quiet", "--bare", "-b", "main", "server.git"]);
        let address = format!("file://{}", root.join("server.git").display());
        run(&root, &["clone", "--quiet", &address, "dev"]);
        let dev = root.join("dev");
        std::fs::write(dev.join(FILE), LIST).unwrap();
        std::fs::create_dir_all(dev.join("refs")).unwrap();
        std::fs::write(dev.join("refs/big.txt"), "not wanted by the game").unwrap();
        run(&dev, &["add", "."]);
        run(&dev, &["commit", "--quiet", "-m", "list"]);
        run(&dev, &["push", "--quiet", "origin", "HEAD:main"]);
        (root, address, dev)
    }

    #[test]
    fn first_sync_preserves_existing_non_git_files() {
        let (root, address, _) = server("preserve-list");
        let home = root.join("player");
        let list = home.join(CHECKOUT);
        std::fs::create_dir_all(list.join("notes")).unwrap();
        let saved = list.join("notes/keep.txt");
        std::fs::write(&saved, b"keep this").unwrap();
        let missing = root.join("missing.git").display().to_string();
        assert!(fetch_first(&home, &[missing]).is_err());
        assert_eq!(std::fs::read(&saved).unwrap(), b"keep this");
        assert!(sync(&home, &[address], fill).trouble.is_some());
        assert_eq!(std::fs::read(&saved).unwrap(), b"keep this");
        assert!(!known(&home));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_first_sync_can_retry_from_a_clean_folder() {
        let (root, address, dev) = server("retry-first");
        let home = root.join("player");
        let missing = root.join("missing.git").display().to_string();
        assert!(fetch_first(&home, &[missing]).is_err());
        assert_eq!(std::fs::read_dir(&home).unwrap().count(), 0);
        run(&dev, &["rm", "--quiet", FILE]);
        run(&dev, &["commit", "--quiet", "-m", "missing list"]);
        run(&dev, &["push", "--quiet", "origin", "HEAD:main"]);
        assert!(fetch_first(&home, std::slice::from_ref(&address)).is_err());
        assert_eq!(std::fs::read_dir(&home).unwrap().count(), 0);
        std::fs::write(dev.join(FILE), LIST).unwrap();
        run(&dev, &["add", FILE]);
        run(&dev, &["commit", "--quiet", "-m", "restore list"]);
        run(&dev, &["push", "--quiet", "origin", "HEAD:main"]);
        let report = sync(&home, &[address], fill);
        assert_eq!(report.file.as_deref(), Some(LIST));
        assert!(known(&home));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn reject_embedded_credentials_and_changed_push_targets() {
        assert!(USUAL.into_iter().all(plain_address));
        for source in ["https://user:example@host/list", "https://host/list?key=example",
                       "ssh://git:example@host/list", "--upload-pack=example"] {
            assert!(!plain_address(source));
        }
        let (root, address, _) = server("target");
        let home = root.join("player");
        let sources = vec![address];
        assert!(sync(&home, &sources, fill).trouble.is_none());
        let list = home.join(CHECKOUT);
        run(&list, &["remote", "set-url", "--push", "origin", "file:///other.git"]);
        note(&home, "Rail?", "Draft").unwrap();
        let report = sync(&home, &sources, fill);
        assert!(report.file.is_none() && report.trouble.is_some());
        assert_eq!((report.sent, report.kept), (0, 1));
        assert_eq!(waiting(&home).unwrap().len(), 1);
        assert!(!git(&list, &["example-invalid-command"]).unwrap_err().contains("example"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn questions_arrive_and_answers_reach_the_server_without_a_merge() {
        let (root, address, dev) = server("sync");
        let home = root.join("player");
        let sources = vec!["file:///nowhere/at-all.git".to_owned(), address];

        // First launch: the list is fetched, and only its top-level files.
        let first = sync(&home, &sources, fill);
        assert_eq!(first.file.as_deref(), Some(LIST), "{:?}", first.trouble);
        assert!(first.trouble.is_none() && known(&home));
        assert!(!home.join(CHECKOUT).join("refs/big.txt").exists());

        // The developers add a question while the player answers another.
        let longer = LIST.to_owned() + "| 3 | d | Map? | |\n";
        std::fs::write(dev.join(FILE), &longer).unwrap();
        run(&dev, &["commit", "--quiet", "-am", "ask more"]);
        run(&dev, &["push", "--quiet", "origin", "HEAD:main"]);
        note(&home, "Night?", "Still wrong").unwrap();
        note(&home, "Night?", "Resolved. Lovely").unwrap();
        let second = sync(&home, &sources, fill);
        assert_eq!((second.sent, second.kept), (1, 0), "{:?}", second.trouble);
        let file = second.file.unwrap();
        assert!(file.contains("| 3 | d | Map? | |") && file.contains("| Night? | Resolved. Lovely |"));
        assert!(waiting(&home).unwrap().is_empty());
        run(&dev, &["pull", "--quiet", "--rebase"]);
        assert_eq!(std::fs::read_to_string(dev.join(FILE)).unwrap(), file);

        // With nothing new to say, nothing is committed.
        let head = run(&dev, &["rev-parse", "origin/main"]);
        let third = sync(&home, &sources, fill);
        assert_eq!((third.sent, third.kept, third.trouble), (0, 0, None));
        run(&dev, &["fetch", "--quiet"]);
        assert_eq!(run(&dev, &["rev-parse", "origin/main"]), head);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn closing_during_a_push_keeps_new_and_replaced_answers_for_next_launch() {
        let (root, address, dev) = server("overlap");
        let home = root.join("player");
        let sources = vec![address];
        note(&home, "Rail?", "First").unwrap();

        // Leave the new jobs unprocessed, as if the game quit during the first push.
        let (jobs, _work) = mpsc::channel();
        let (_, news) = mpsc::channel();
        let mut card = Link { home: home.clone(), jobs, news: Mutex::new(news), busy: 0 };
        let first = sync(&home, &sources, |file, cell, answer| {
            card.answer("Rail?", "Revised").unwrap();
            card.answer("Night?", "Second").unwrap();
            fill(file, cell, answer)
        });
        drop(card);
        assert_eq!(first.sent, 1);
        assert!(first.file.unwrap().contains("| Rail? | First |"));
        assert_eq!(waiting(&home).unwrap().len(), 2);

        let next = sync(&home, &sources, fill);
        assert_eq!((next.sent, next.kept, next.trouble), (2, 0, None));
        run(&dev, &["pull", "--quiet", "--rebase"]);
        let file = std::fs::read_to_string(dev.join(FILE)).unwrap();
        assert!(file.contains("| Rail? | Revised |") && file.contains("| Night? | Second |"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_answer_given_offline_waits_and_is_sent_later() {
        let (root, address, dev) = server("offline");
        let home = root.join("player");
        let sources = vec![address];
        assert!(sync(&home, &sources, fill).trouble.is_none());

        // The server goes away: the answer stays here and still shows.
        std::fs::rename(root.join("server.git"), root.join("away.git")).unwrap();
        note(&home, "Rail?", "Partly resolved").unwrap();
        let offline = sync(&home, &sources, fill);
        assert!(offline.trouble.is_some());
        assert_eq!((offline.sent, offline.kept), (0, 1));
        assert!(offline.file.unwrap().contains("| Rail? | Partly resolved |"));

        // Back again, and a question the developers removed takes its
        // waiting answer with it.
        std::fs::rename(root.join("away.git"), root.join("server.git")).unwrap();
        note(&home, "Gone?", "Resolved").unwrap();
        let online = sync(&home, &sources, fill);
        assert_eq!((online.sent, online.kept, online.trouble), (1, 0, None));
        run(&dev, &["pull", "--quiet", "--rebase"]);
        assert!(std::fs::read_to_string(dev.join(FILE)).unwrap().contains("| Rail? | Partly resolved |"));

        // Nobody without access gets anything, and nothing is left behind.
        let stranger = root.join("stranger");
        let none = sync(&stranger, &["file:///nowhere/at-all.git".to_owned()], fill);
        assert!(none.file.is_none() && none.trouble.is_some() && !known(&stranger));
        let _ = std::fs::remove_dir_all(root);
    }
}
