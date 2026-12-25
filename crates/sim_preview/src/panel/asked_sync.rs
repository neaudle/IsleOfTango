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

/// The Git address of a checkout of the list standing beside the game, as it
/// does on a developer's computer: a sign that the list can be reached.
pub(crate) fn nearby() -> Option<String> {
    let starts = [std::env::current_dir().ok(), std::env::current_exe().ok()];
    starts.iter().flatten().flat_map(|p| p.ancestors()).find_map(|folder| {
        NEARBY.iter().map(|name| folder.join(name)).filter(|c| c.join(FILE).is_file()).find_map(|c| {
            git(&c, &["remote", "get-url", "origin"]).ok().map(|u| u.trim().to_owned()).filter(|u| !u.is_empty())
        })
    })
}

/// The addresses to try, most particular first.
pub(crate) fn sources(nearby: Option<String>) -> Vec<String> {
    let mut all: Vec<String> = std::env::var(REPO_ENV).ok().filter(|v| !v.is_empty()).into_iter().collect();
    all.extend(nearby);
    all.extend(USUAL.iter().map(|s| (*s).to_owned()));
    all.dedup();
    all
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
    let said = String::from_utf8_lossy(&out.stderr);
    let line = said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("Git failed").trim();
    Err(line.trim_start_matches("fatal: ").trim_start_matches("error: ").to_owned())
}

fn fetch_first(home: &Path, sources: &[String]) -> Result<(), String> {
    std::fs::create_dir_all(home).map_err(|_| "Cannot make a folder for the questions".to_owned())?;
    let mut why = "No address for the questions".to_owned();
    for source in sources {
        // Top-level files only: the list is a few pages of a large repository.
        for thin in [&["--filter=blob:none", "--sparse"][..], &[]] {
            let mut args = vec!["clone", "--quiet", "--depth", "1"];
            args.extend(thin);
            args.extend([source.as_str(), CHECKOUT]);
            match git(home, &args) {
                Ok(_) if home.join(CHECKOUT).join(FILE).is_file() => return Ok(()),
                Ok(_) => why = "The questions are not at that address".to_owned(),
                Err(e) => why = e,
            }
            let _ = std::fs::remove_dir_all(home.join(CHECKOUT));
        }
    }
    Err(why)
}

fn waiting(home: &Path) -> Vec<(String, String)> {
    let text = std::fs::read_to_string(home.join(WAITING)).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    lines.chunks_exact(2).map(|pair| (pair[0].to_owned(), pair[1].to_owned())).collect()
}

fn keep(home: &Path, answers: &[(String, String)]) {
    let path = home.join(WAITING);
    if answers.is_empty() {
        let _ = std::fs::remove_file(path);
        return;
    }
    let text: String = answers.iter().map(|(cell, answer)| format!("{cell}\n{answer}\n")).collect();
    let _ = std::fs::create_dir_all(home);
    let _ = std::fs::write(path, text);
}

/// Notes an answer as waiting to be sent; a newer answer to the same
/// question replaces the older one.
pub(crate) fn note(home: &Path, cell: &str, answer: &str) {
    let flat = |s: &str| s.replace(['\r', '\n'], " ");
    let mut all = waiting(home);
    all.retain(|(c, _)| *c != flat(cell));
    all.push((flat(cell), flat(answer)));
    keep(home, &all);
}

/// One round: fetch the list, put the waiting answers in, send them.
pub(crate) fn sync(home: &Path, sources: &[String], fill: Fill) -> Synced {
    let list = home.join(CHECKOUT);
    let path = list.join(FILE);
    if !known(home)
        && let Err(why) = fetch_first(home, sources)
    {
        return Synced { kept: waiting(home).len(), trouble: Some(why), ..Synced::default() };
    }
    let mut answers = waiting(home);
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
    keep(home, &answers);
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
    jobs: mpsc::Sender<Option<(String, String)>>,
    /// Behind a lock only so that the game's resources may hold a link.
    news: Mutex<mpsc::Receiver<Synced>>,
    /// Rounds asked for and not yet reported.
    pub busy: usize,
}

impl Link {
    pub(crate) fn open(home: PathBuf, sources: Vec<String>, fill: Fill) -> Self {
        let (jobs, work) = mpsc::channel::<Option<(String, String)>>();
        let (report, news) = mpsc::channel();
        std::thread::spawn(move || {
            for job in work {
                if let Some((cell, answer)) = job {
                    note(&home, &cell, &answer);
                }
                if report.send(sync(&home, &sources, fill)).is_err() {
                    break;
                }
            }
        });
        Self { jobs, news: Mutex::new(news), busy: 0 }
    }

    /// Fetches the list again.
    pub(crate) fn refresh(&mut self) {
        if self.jobs.send(None).is_ok() {
            self.busy += 1;
        }
    }

    /// Sends an answer, keeping it here until it has arrived.
    pub(crate) fn answer(&mut self, cell: &str, answer: &str) {
        if self.jobs.send(Some((cell.to_owned(), answer.to_owned()))).is_ok() {
            self.busy += 1;
        }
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
        note(&home, "Night?", "Still wrong");
        note(&home, "Night?", "Resolved. Lovely");
        let second = sync(&home, &sources, fill);
        assert_eq!((second.sent, second.kept), (1, 0), "{:?}", second.trouble);
        let file = second.file.unwrap();
        assert!(file.contains("| 3 | d | Map? | |") && file.contains("| Night? | Resolved. Lovely |"));
        assert!(waiting(&home).is_empty());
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
    fn an_answer_given_offline_waits_and_is_sent_later() {
        let (root, address, dev) = server("offline");
        let home = root.join("player");
        let sources = vec![address];
        assert!(sync(&home, &sources, fill).trouble.is_none());

        // The server goes away: the answer stays here and still shows.
        std::fs::rename(root.join("server.git"), root.join("away.git")).unwrap();
        note(&home, "Rail?", "Partly resolved");
        let offline = sync(&home, &sources, fill);
        assert!(offline.trouble.is_some());
        assert_eq!((offline.sent, offline.kept), (0, 1));
        assert!(offline.file.unwrap().contains("| Rail? | Partly resolved |"));

        // Back again, and a question the developers removed takes its
        // waiting answer with it.
        std::fs::rename(root.join("away.git"), root.join("server.git")).unwrap();
        note(&home, "Gone?", "Resolved");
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
