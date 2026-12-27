//! What residents actually say when they talk.
//!
//! `social.rs` already decides everything that matters about a conversation:
//! who opened it and with what in mind, whether it was welcome, what help,
//! news, tips or bulletin passed between the two, and how each came away
//! feeling. This module only puts words to that: two to four short lines,
//! kept on the conversation's own event (`Event::said`).
//!
//! Every line is drawn from something true at that minute: the weather over
//! their heads, how hungry or worn the speaker is, the job the other was
//! found at, what each of them likes, wants, remembers and cannot stand, and
//! the events the conversation itself logged (gossip passed on, a bulletin
//! retold, a pastime suggested, a quarrel). Nothing here changes the
//! simulation; the choice of wording uses `draw`, a pure function of the
//! seed, the pair and the minute, with recent exchanges breaking ties.
use super::*;

/// One thing said aloud, by whom.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub who: Id,
    pub text: String,
}

/// How a resident was found when the other came up to talk.
#[derive(Clone, Copy)]
pub(super) struct Bearing {
    pub act: Act,
    pub hunger: i32,
    pub fatigue: i32,
    pub strain: i32,
    /// How often the two had talked before.
    pub familiar: u32,
    /// Whether they already owed the other a favor.
    pub owes: bool,
    rift: Option<u64>,
    pub missed_at: Option<Id>,
    pub favor_room: Option<Id>,
}

/// What `Sim::talk` settled about one conversation.
pub(super) struct Talked<'a> {
    pub intent: &'a str,
    pub accepted: bool,
    pub regret: Option<&'a str>,
    /// The newest event before the conversation began; everything after it
    /// in the same minute between the two is part of what was said.
    pub before: u64,
    /// The speaker's and the listener's bearing as the talk opened.
    pub was: [Bearing; 2],
    /// How the speaker and the listener each took it.
    pub feelings: [i32; 2],
    /// A quarrel not put down stands between them.
    pub cold: bool,
    /// Helper, recipient, and whether the help returns an earlier favor.
    pub aid: Option<(Id, Id, bool)>,
    pub cleanup: Option<storms::SpellKind>,
    pub stacking: bool,
    /// The observer's whisper that sent the speaker here (`whisper.rs`).
    pub nudged: Option<crate::whisper::Nudge>,
}

const HUNGRY: i32 = 250;
const TIRED: i32 = 800;
const SORE: i32 = 200;

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn lower(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or(String::new(), |f| f.to_lowercase().chain(c).collect())
}

fn upper(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

fn a(noun: &str) -> String {
    let vowel = noun
        .chars()
        .next()
        .is_some_and(|c| "aeiouAEIOU".contains(c));
    format!("{} {noun}", if vowel { "an" } else { "a" })
}

/// A resident's authored history, as they would tell it themselves:
/// "Worked aboard the ferry, now a kelp grower" is "I worked aboard the ferry."
/// A line that is not a past of their own ("Lives in Reach") tells nothing.
pub(crate) fn own_past(history: &str) -> Option<String> {
    let head = history
        .split(", now ")
        .next()
        .unwrap_or(history)
        .trim_end_matches('.');
    let (word, rest) = head.split_once(' ')?;
    let mine = |s: &str| {
        format!(" {s} ")
            .replace(" her ", " my ")
            .replace(" his ", " my ")
            .replace(" their ", " my ")
            .replace(" and has ", " and have ")
            .trim()
            .to_string()
    };
    let rest = mine(rest);
    Some(match word {
        "Former" => format!("I was {} before this.", a(&rest)),
        "Veteran" | "Longtime" => format!("{} {rest}, that's me.", upper(&a(&lower(word)))),
        "Born" => format!("I was born {rest}."),
        "Raised" if ["near ", "in ", "on ", "at ", "by ", "above "].iter().any(|p| rest.starts_with(p)) => {
            format!("I was raised {rest}.")
        }
        "Shares" | "Works" | "Rents" | "Keeps" | "Spends" => {
            format!("I {} {rest}.", lower(word).trim_end_matches('s'))
        }
        "Has" => format!("I have {rest}."),
        "Grew" | "Raised" | "Worked" | "Returned" | "Apprenticed" | "Moved" | "Came"
        | "Trained" | "Left" | "Learned" | "Was" | "Used" | "Turned" | "Transferred" | "Took"
        | "Serviced" | "Served" | "Opened" | "Once" | "Married" | "Inherited" | "Fished"
        | "Cooked" | "Converted" | "Tried" | "Started" | "Taught" | "Spent" | "Brought" | "Carried" => format!("I {} {rest}.", lower(word)),
        _ => return None,
    })
}

struct Cx<'a> {
    sim: &'a Sim,
    t: &'a Talked<'a>,
    i: Id,
    j: Id,
    now: Minute,
    weather: &'a Weather,
    outdoor: bool,
    variant: u64,
}

impl Cx<'_> {
    fn p(&self, x: Id) -> &Person {
        &self.sim.s.data.people[x]
    }
    fn you(&self) -> &str {
        first(&self.p(self.j).name)
    }
    fn roll(&self, salt: u64, n: usize) -> usize {
        (draw(self.sim.s.seed, self.i * 311 + self.j, self.now + 400 + salt + self.variant * 101) % n.max(1) as u64)
            as usize
    }
    /// One of `xs`, with the pair's names and trades filled in.
    fn say(&self, salt: u64, xs: &[&str]) -> String {
        self.fill(xs[self.roll(salt, xs.len())])
    }
    fn fill(&self, s: &str) -> String {
        let (a, b) = (self.p(self.i), self.p(self.j));
        // Namesakes can sound like one resident talking to themselves.
        // Keep the short name for matching memories, but address each
        // other by full name when both share a given name.
        let (me, you) = (first(&a.name), first(&b.name));
        let namesakes = me == you;
        s.replace("{hello}", self.hello())
            .replace("{me}", if namesakes { &a.name } else { me })
            .replace("{you}", if namesakes { &b.name } else { you })
            .replace("{task}", &b.task)
            .replace("{mytask}", &a.task)
            .replace("{likes}", &b.likes)
            .replace("{mylikes}", &a.likes)
            .replace("{Likes}", &upper(&b.likes))
            .replace("{dislikes}", &b.dislikes)
            .replace("{Dislikes}", &upper(&b.dislikes))
            .replace("{mydislikes}", &a.dislikes)
            .replace("{Mydislikes}", &upper(&a.dislikes))
            .replace("{role}", &b.role)
            .replace("{myrole}", &a.role)
    }
    fn hour(&self) -> u64 {
        self.now % 1440 / 60
    }
    fn hello(&self) -> &'static str {
        match self.hour() {
            4..=11 => "Morning",
            12..=16 => "Afternoon",
            17..=21 => "Evening",
            _ => "Hello",
        }
    }
    fn late(&self) -> bool {
        !(4..22).contains(&self.hour())
    }
    fn kin(&self) -> bool {
        self.p(self.i).home == self.p(self.j).home
    }
    fn neighbours(&self) -> bool {
        let d = &self.sim.s.data;
        d.district(self.p(self.i).home) == d.district(self.p(self.j).home)
    }
    /// How the listener took it, setting aside that nobody enjoys being
    /// grumbled at or contradicted: only a listener who minded more than
    /// that answers coldly.
    fn temper(&self) -> i32 {
        self.t.feelings[1]
            + if matches!(self.t.intent, "complain" | "disagree") {
                4
            } else {
                0
            }
    }
    fn warm(&self) -> bool {
        self.temper() > 0
    }
    fn cool(&self) -> bool {
        self.temper() < 0
    }
    /// The weather worth a remark, if any.
    fn sky(&self) -> Option<&'static str> {
        let w = self.weather;
        Some(if w.wind_kmh >= 45 {
            "wind"
        } else if w.precip && w.celsius <= 0 {
            "snow"
        } else if w.precip {
            "rain"
        } else if w.fog {
            "fog"
        } else if w.celsius <= -2 {
            "cold"
        } else {
            return None;
        })
    }
    /// A memory of the listener the speaker has carried since before the
    /// story began: "Leo repaired the stove" is "you repaired the stove".
    /// Kind ones are thanked for; the others are still held against them.
    fn old_memory(&self, kind: bool) -> Option<String> {
        let a = self.p(self.i);
        if a.friend != self.j {
            return None;
        }
        let rest = a.memory.strip_prefix(self.you())?.strip_prefix(' ')?;
        let verb = rest.split(' ').next()?;
        let grudge = matches!(
            verb,
            "missed" | "lost" | "forgot" | "burned" | "stained" | "shorted" | "scolded"
                | "dropped" | "broke" | "ate" | "left" | "challenged"
        );
        let known = grudge
            || matches!(
                verb,
                "repaired" | "brought" | "shared" | "lent" | "helped" | "carried" | "found"
                    | "showed" | "kept" | "covered" | "taught" | "saved" | "praised" | "paid"
                    | "loaned" | "freed" | "fixed" | "donated"
            );
        (known && grudge != kind).then(|| rest.to_string())
    }

    /// Someone the listener lives with and the speaker does not.
    fn housemate(&self) -> Option<Id> {
        if self.kin() {
            return None;
        }
        let home = self.sim.household(self.p(self.j).home);
        let others: Vec<Id> = home.into_iter().filter(|&x| x != self.j && x != self.i).collect();
        (!others.is_empty()).then(|| others[self.roll(15, others.len())])
    }
    /// How someone at home is, as the one who lives with them knows it.
    fn ask_after_home(&self) -> (String, String) {
        let who = self.housemate().unwrap();
        let name = first(&self.p(who).name).to_string();
        let them = self.sim.get(who);
        let open = self
            .say(16, &["How's NAME these days?", "And NAME? Keeping well?", "I haven't seen NAME in a while. All well at home?"])
            .replace("NAME", &name);
        let reply = if them.ill_until > self.now {
            self.say(17, &["In bed with a cold. I've been carrying up broth.", "Laid up with a cold, poor thing."])
        } else if them.act == Act::Sleep {
            self.say(17, &["Asleep, last I looked.", "Sleeping. I crept out so as not to wake anyone."])
        } else if them.act == Act::Work {
            self.say(17, &["Working. I'll hardly see NAME today.", "At work, same as ever."])
        } else if self.sim.friends(self.j, who) {
            self.say(17, &["Well. We get on better than ever.", "Grand. I'll say you asked."])
        } else {
            self.say(17, &["Well enough. I'll say you asked.", "Same as ever. You know NAME."])
        };
        (open, reply.replace("NAME", &name))
    }
    /// The listener's oldest friend, when the speaker is neither that
    /// friend nor of the same house.
    fn their_friend(&self) -> Option<Id> {
        let friend = self.p(self.j).friend;
        (friend != self.i
            && friend != self.j
            && self.p(friend).home != self.p(self.j).home
            && self.sim.active_resident(friend).is_some())
        .then_some(friend)
    }
    fn ask_after_friend(&self) -> (String, String) {
        let who = self.their_friend().unwrap();
        let name = first(&self.p(who).name).to_string();
        let bond = self.sim.get(self.j).bonds.get(&who);
        let open = self
            .say(18, &["Seen much of NAME lately?", "You and NAME still thick as thieves?", "What's NAME up to these days?"])
            .replace("NAME", &name);
        let reply = if bond.is_some_and(|b| b.rift.is_some() || b.feud.is_some()) {
            self.say(19, &["We're not speaking, just now.", "Don't ask me about NAME."])
        } else if bond.is_some_and(|b| b.owed > 0) {
            self.say(19, &["I owe NAME a favor, as it happens. I should go round.", "NAME did me a good turn lately. I've not paid it back."])
        } else if bond.is_none_or(|b| b.familiar == 0) {
            self.say(19, &["Not for a while. I should look in.", "We keep missing each other."])
        } else {
            self.say(19, &["We had a word only lately. Same old NAME.", "Often enough. NAME doesn't change."])
        };
        (open, reply.replace("NAME", &name))
    }

    /// Story cuts can put the same words in two people's mouths seconds
    /// apart. Try alternate *pairs*, keeping the outcome and the presence
    /// of a follow-up question fixed. Leave special exchanges alone.
    fn opening(&self) -> Option<(String, String)> {
        let choose = |c: &Self| {
            if !c.t.accepted {
                return Some(c.refused());
            }
            Some(match c.t.intent {
                "offer help" | "request help" => c.help(),
                "make amends" | "apologize" => c.amends(),
                "greet" => c.greet(),
                "chat" => c.chat(),
                "question" => c.question(),
                "complain" => c.complain(),
                "appreciate" => c.appreciate(),
                "disagree" => c.disagree(),
                _ => return None,
            })
        };
        let mut best = choose(self)?;
        let repeated = |pair: &(String, String)| {
            let mut seen = [false; 2];
            for e in self.sim.s.events.iter().rev().take(1536)
                .take_while(|e| self.now.saturating_sub(e.time) < 60)
            {
                for line in &e.said {
                    seen[0] |= line.text == pair.0;
                    seen[1] |= line.text == pair.1;
                }
            }
            u8::from(seen[0]) + u8::from(seen[1])
        };
        let mut score = repeated(&best);
        for variant in 1..=4 {
            if score == 0 {
                break;
            }
            let next = choose(&Self { variant, ..*self })?;
            if next == best || next.1.ends_with(" You?") != best.1.ends_with(" You?") {
                continue;
            }
            let cost = repeated(&next);
            if cost < score {
                best = next;
                score = cost;
            }
        }
        Some(best)
    }

    fn greet(&self) -> (String, String) {
        let [_, b] = self.t.was;
        let (pa, pb) = (self.p(self.i), self.p(self.j));
        if !self.neighbours() && self.t.was[0].familiar == 0 {
            let open = if pa.role.is_empty() || pa.age < 14 {
                self.say(1, &["I don't think we've met. I'm {me}."])
            } else {
                let from = &self.sim.s.data.settlements[self.sim.s.data.district(pa.home)].name;
                self.say(
                    1,
                    &[
                        "I don't think we've met. I'm {me}, {myrole} over in FROM.",
                        "We keep passing each other. {me}. I'm from FROM.",
                        "I'm over from FROM for the day. {me}.",
                    ],
                )
                .replace("FROM", from)
            };
            let reply = if pb.role.is_empty() || pb.age < 14 {
                self.say(2, &["I'm {you}.", "{you}. Hello."])
            } else {
                self.say(
                    2,
                    &[
                        "{you}. ROLE. Good to know you.",
                        "I'm {you}. I've seen you about.",
                        "{you}. I'm ROLE, for my sins.",
                    ],
                )
                .replace("ROLE", &upper(&a(&pb.role)))
                .replace(". I'm A ", ". I'm a ")
                .replace(". I'm An ", ". I'm an ")
            };
            return (open, reply);
        }
        let sky = self.sky().filter(|_| self.outdoor || self.roll(3, 3) == 0);
        let meal = match self.hour() {
            5..=9 => "breakfast",
            11..=13 => "lunch",
            17..=20 => "supper",
            _ => "",
        };
        let topic = if self.late() && self.roll(4, 5) < 3 {
            "late"
        } else if let Some(sky) = sky.filter(|_| self.roll(5, 5) < 3) {
            sky
        } else if !meal.is_empty() && pb.machine.is_none() && self.roll(9, 4) == 0 {
            "meal"
        } else {
            "plain"
        };
        if topic == "meal" && !self.cool() {
            let open = self
                .say(6, &["Had your MEAL yet, {you}?", "{hello}, {you}. Eaten yet?", "Been in for MEAL, {you}?"])
                .replace("MEAL", meal);
            let reply = if b.hunger >= HUNGRY {
                self.say(7, &["Not yet, and I'm starving.", "No. I'm about ready to eat the table."])
            } else if b.hunger >= 150 {
                self.say(7, &["Not yet. Soon.", "On my way, once I'm done here.", "Not yet. Walk over with me?"])
            } else {
                self.say(7, &["I have. Couldn't eat another thing.", "Just now. You?", "A while back, {me}."])
            };
            return (open, reply);
        }
        // What the plain hello amounted to: a question after the other, a
        // "there you are" at home, gladness at the sight of them, or a bare
        // good day. The answer has to fit it.
        let plain: &[(&str, &str)] = if self.kin() {
            &[
                ("There you are, {you}.", "there"),
                ("{hello}, {you}.", "hello"),
                ("{you}. How's your day been?", "ask"),
            ]
        } else {
            &[
                ("{hello}, {you}.", "hello"),
                ("{hello}, {you}. How are you keeping?", "ask"),
                ("{you}. Good to see you.", "glad"),
                ("How's things, {you}?", "ask"),
            ]
        };
        let (plain, hail) = plain[self.roll(6, plain.len())];
        let open = match topic {
            "late" => self.say(6, &["You're up late, {you}.", "Can't sleep either, {you}?", "Still up, {you}?"]),
            "wind" => self.say(
                6,
                &[
                    "Hold on to your hat, {you}.",
                    "{hello}. That wind would take a door off.",
                    "Blowing hard enough for you, {you}?",
                ],
            ),
            "rain" => self.say(
                6,
                &[
                    "Wet enough for you, {you}?",
                    "{hello}, {you}. Nothing's going to dry today.",
                    "{hello}. I'm soaked through already.",
                ],
            ),
            "snow" => self.say(6, &["{hello}, {you}. It's still coming down.", "Mind the steps, {you}. It's settling."]),
            "fog" => self.say(
                6,
                &[
                    "{hello}. Can't see the water in this.",
                    "Is that you, {you}? This fog.",
                ],
            ),
            "cold" => self.say(6, &["{hello}, {you}. Bitter out.", "Cold enough for you, {you}?"]),
            _ => self.fill(plain),
        };
        let asked = hail == "ask";
        let reply = match topic {
            // A remark about the hour or the weather is answered in kind.
            "late" if self.cool() => self.say(7, &["So are you.", "I could say the same, {me}."]),
            "late" if b.fatigue >= TIRED => self.say(7, &["Not for much longer. I'm dropping.", "I'm on my way to bed, {me}."]),
            "late" => self.say(7, &["Couldn't settle.", "Too much in my head, {me}.", "Not for much longer."]),
            "wind" | "rain" | "snow" | "fog" | "cold" if self.cool() => {
                self.say(7, &["So it is.", "I'd noticed, {me}.", "It's weather. It happens."])
            }
            "wind" => self.say(7, &["It'll blow itself out. It always does.", "I've stopped noticing, {me}.", "I nearly lost the door to it this morning."]),
            "rain" => self.say(7, &["It'll pass. It always does.", "Good for the cisterns, anyway.", "I've given up on dry socks, {me}."]),
            "snow" => self.say(7, &["Pretty, until you have to shovel it.", "I don't mind it, {me}."]),
            "fog" => self.say(7, &["It's me. I nearly walked past you.", "It'll lift by noon. Maybe."]),
            "cold" => self.say(7, &["I've two jumpers on, {me}.", "Keeps you moving, at least."]),
            _ if self.cool() && asked => self.say(7, &["Well enough.", "I've had better days, {me}.", "Fine. Busy."]),
            _ if self.cool() => self.say(
                7,
                &["{hello}, {me}. I can't stop.", "{hello}. I'm poor company today, {me}.", "Oh. {hello}, {me}."],
            ),
            _ if b.act == Act::Work && !pb.task.is_empty() && self.roll(8, 4) < 3 => {
                if asked {
                    self.say(7, &["Busy. I've to {task} before I'm done.", "Run off my feet, {me}. I still have to {task}."])
                } else {
                    self.say(
                        7,
                        &[
                            "{hello}, {me}. Can't stop long, I still have to {task}.",
                            "{hello}. Don't mind me, I have to {task}.",
                        ],
                    )
                }
            }
            _ if b.hunger >= HUNGRY => {
                if asked {
                    self.say(7, &["Hungry, mostly. I've not eaten yet.", "I'll be better once I've eaten, {me}."])
                } else {
                    self.say(
                        7,
                        &[
                            "{hello}, {me}. I'll be better company once I've eaten.",
                            "{hello}. I'm off to find something to eat.",
                        ],
                    )
                }
            }
            _ if b.fatigue >= TIRED => {
                if asked {
                    self.say(7, &["Tired, {me}. It's been a long one.", "Ask me again after I've slept.", "Just about awake."])
                } else {
                    self.say(7, &["{hello}, {me}. Don't mind the yawning.", "{hello}. I'm half asleep, don't mind me."])
                }
            }
            _ if b.strain >= SORE => {
                if asked {
                    self.say(7, &["My shoulders are complaining, but I'm upright.", "Sore, but still standing."])
                } else {
                    self.say(7, &["{hello}, {me}. Sore, but still standing.", "{hello}. Mind my back, I've been lifting all day."])
                }
            }
            _ => match hail {
                "ask" => self.say(
                    7,
                    &["Well enough, {me}. You?", "Can't complain, {me}.", "Same as ever. You?", "All the better for seeing you."],
                ),
                "glad" => self.say(7, &["And you, {me}.", "Likewise. It's been a while.", "Better for seeing you."]),
                "there" => self.say(7, &["Here I am.", "Were you looking for me?", "{hello}, {me}."]),
                _ => self.say(7, &["{hello}, {me}.", "{hello}, {me}. Good to see you.", "{me}. {hello} to you."]),
            },
        };
        (open, reply)
    }

    fn chat(&self) -> (String, String) {
        let (pa, pb) = (self.p(self.i), self.p(self.j));
        let mut topics = vec!["likes"];
        if !pb.task.is_empty() {
            topics.push("task");
        }
        if !pb.goal.is_empty() && !pb.goal.starts_with("Make time") {
            topics.push("goal");
        }
        if !pa.task.is_empty() {
            topics.push("mine");
        }
        if pb.likes.is_empty() {
            topics.remove(0);
        }
        // What they are after this month, or have just got (`wishes.rs`).
        if self.wish_talk().is_some() {
            topics.push("wish");
            topics.push("wish");
        }
        // A thing with a name that the other has had to do with (`legends.rs`).
        let legend = self.sim.legend_talk(self.i, self.j, self.now, self.roll(41, 30) as u64);
        if legend.is_some() {
            topics.extend(["legend"; 3]);
        }
        if self.housemate().is_some() {
            topics.push("home");
        }
        if self.their_friend().is_some() {
            topics.push("friend");
        }
        if topics.is_empty() {
            return self.greet();
        }
        match topics[self.roll(11, topics.len())] {
            "wish" => self.wish_talk().unwrap(),
            "legend" => legend.unwrap(),
            "home" => self.ask_after_home(),
            "friend" => self.ask_after_friend(),
            "task" => (
                self.say(
                    12,
                    &[
                        "Did you get to {task} yet?",
                        "Still have to {task} today?",
                        "I hear it's on you to {task}.",
                    ],
                ),
                if self.t.was[1].act == Act::Work {
                    self.say(13, &["In the middle of it, as you see.", "Getting there, {me}.", "That's what I'm at now."])
                } else {
                    self.say(
                        13,
                        &[
                            "It can wait an hour.",
                            "Later. I'm giving myself a breather.",
                            "Don't remind me, {me}.",
                        ],
                    )
                },
            ),
            "goal" => (
                format!("Do you still want to {}?", lower(&pb.goal)),
                self.say(
                    13,
                    &[
                        "One day. When there's time.",
                        "Closer than last year, {me}.",
                        "I haven't given up on it.",
                    ],
                ),
            ),
            "mine" => (
                self.say(
                    12,
                    &[
                        "I'm meant to {mytask}, and here I am talking.",
                        "I ought to go and {mytask}. In a minute.",
                    ],
                ),
                self.say(13, &["It'll still be there, {me}.", "Then stay a minute. It's not going anywhere.", "I won't tell anyone."]),
            ),
            _ if pa.likes == pb.likes => (
                self.say(12, &["We should get together over {likes} one of these days.", "When did we last make time for {likes}, {you}?"]),
                self.say(13, &["Name the evening, {me}.", "Too long. Let's fix that."]),
            ),
            _ => (
                self.say(
                    12,
                    &[
                        "Getting any time for {likes} these days?",
                        "Still keen on {likes}, {you}?",
                        "How's the {likes} going?",
                    ],
                ),
                self.say(
                    13,
                    &[
                        "Not as much as I'd like.",
                        "Whenever there's a free hour.",
                        "It's the one thing I make time for.",
                    ],
                ),
            ),
        }
    }

    /// Asking after what the other is hoping for, or has just had come
    /// true. Never asked by the very person it is about.
    fn wish_talk(&self) -> Option<(String, String)> {
        let sim = self.sim;
        if let Some(g) = sim.wish_granted(self.j).filter(|g| g.at + 3 * 1440 > self.now && g.at < self.now) {
            if g.peer == Some(self.i) || g.wish.with == Some(self.i) {
                return None;
            }
            let did = sim.granted_words(g).replace("their own", "your own");
            return Some((
                self.fill(
                    [
                        "I hear you DID, {you}.",
                        "Is it true, {you}? You DID?",
                        "They're saying you DID.",
                    ][self.roll(31, 3)],
                )
                .replace("DID", &did),
                self.say(
                    32,
                    &[
                        "I did. Ask me again tomorrow, I'm not tired of saying it.",
                        "It's true. I'm trying not to go on about it.",
                        "I did, {me}. I keep checking it happened.",
                        "True. I don't know what to want next.",
                    ],
                ),
            ));
        }
        let w = sim.wish(self.j)?;
        if w.with == Some(self.i) || w.since + 720 > self.now {
            return None;
        }
        let text = sim.wish_text(self.j)?;
        let (yours, mine) = (text.replace("their own", "your own"), text.replace("their own", "my own"));
        let tries = w.tries;
        Some(match self.roll(33, 3) {
            0 => (
                format!("Do you still want to {yours}?"),
                if tries > 2 {
                    self.say(34, &["More than I did the first time I tried.", "Don't ask how it's going, {me}.", "I'm closer. I can tell."])
                } else {
                    self.say(34, &["I haven't given up on it.", "I do. Don't tell anyone, {me}.", "I think about it more than I let on."])
                },
            ),
            1 => (
                self.say(34, &["What are you after these days, {you}?", "Is there something you're hoping for, {you}?"]),
                [format!("I want to {mine}. That's all."), format!("To {mine}. It isn't much to ask.")][self.roll(35, 2)].clone(),
            ),
            _ => (
                format!("Any nearer to it, {}? You wanted to {yours}.", first(&self.p(self.j).name)),
                if tries > 2 {
                    self.say(34, &["I've lost count of the tries. That's a kind of nearer.", "Nearer. Not near."])
                } else {
                    self.say(34, &["Not yet. But I haven't started worrying.", "Ask me after the weekend, {me}."])
                },
            ),
        })
    }

    fn question(&self) -> (String, String) {
        let pb = self.p(self.j);
        let past = own_past(&pb.history);
        let mut topics = vec![];
        if past.is_some() {
            topics.push("past");
        }
        if !pb.goal.is_empty() {
            topics.push("goal");
        }
        if !pb.likes.is_empty() {
            topics.push("likes");
        }
        if self.wish_talk().is_some() {
            topics.push("wish");
        }
        if !pb.dislikes.is_empty() {
            topics.push("dislikes");
        }
        if !pb.memory.is_empty() {
            topics.push("memory");
        }
        if !pb.task.is_empty() {
            topics.push("work");
        }
        if self.housemate().is_some() {
            topics.push("home");
        }
        if self.their_friend().is_some() {
            topics.push("friend");
        }
        if topics.is_empty() {
            return self.greet();
        }
        match topics[self.roll(21, topics.len())] {
            "wish" => self.wish_talk().unwrap(),
            "home" => self.ask_after_home(),
            "friend" => self.ask_after_friend(),
            "past" => (
                if pb.role.is_empty() {
                    self.say(22, &["I've never asked, {you}. Where were you before?"])
                } else {
                    self.say(
                        22,
                        &[
                            "What did you do before all this, {you}?",
                            "How did you come to be ROLE, {you}?",
                            "I've never asked. Where were you before?",
                        ],
                    )
                    .replace("ROLE", &a(&pb.role))
                },
                past.unwrap(),
            ),
            "goal" => (
                self.say(
                    22,
                    &[
                        "What would you do if the work ever let up?",
                        "Is there something you're still meaning to do, {you}?",
                        "What do you want out of the next year?",
                    ],
                ),
                if pb.goal.starts_with("Make time") {
                    self.say(23, &["Make time for {likes}. That's all I want.", "More {likes}, less of everything else."])
                } else {
                    [
                        format!("I want to {}.", lower(&pb.goal)),
                        format!("I'd like to {}. I think about it more than I let on.", lower(&pb.goal)),
                    ][self.roll(23, 2)]
                    .clone()
                },
            ),
            "likes" => (
                self.say(
                    22,
                    &[
                        "What do you do with a free evening, {you}?",
                        "What keeps you sane out here?",
                    ],
                ),
                self.say(23, &["{Likes}. Always has been.", "{Likes}, when I get the chance."]),
            ),
            "dislikes" => (
                self.say(
                    22,
                    &[
                        "Is there anything about this place you can't stand?",
                        "What gets under your skin, {you}?",
                    ],
                ),
                self.say(
                    23,
                    &[
                        "{Dislikes}. Don't get me started.",
                        "{Dislikes}. Everything else I can live with.",
                    ],
                ),
            ),
            "memory" => (
                self.say(
                    22,
                    &[
                        "What's a day here you won't forget?",
                        "Tell me something that stuck with you, {you}.",
                    ],
                ),
                {
                    // A memory of the very person asking is told to their face.
                    let told = pb.memory.trim_end_matches('.');
                    let asker = first(&self.p(self.i).name);
                    let told = match told.strip_prefix(asker).and_then(|rest| rest.strip_prefix(' ')) {
                        Some(deed) => format!("You {deed}"),
                        None => told.to_string(),
                    };
                    format!(
                        "{told}. {}",
                        ["I still think about that.", "Funny what stays with you."][self.roll(23, 2)]
                    )
                },
            ),
            _ => (
self.say(
                    22,
                    &[
                        "What's on for you today, {you}?",
                        "What have they got you doing?",
                        "What does ROLE do all day, really?",
                        "Much left to do today, {you}?",
                    ],
                )
                .replace("ROLE", &if pb.role.is_empty() { "a body".to_string() } else { a(&pb.role) }),
                self.say(23, &["I have to {task}. Same as yesterday.", "Mostly I {task}.", "I've to {task}, and then we'll see."]),
            ),
        }
    }

    fn complain(&self) -> (String, String) {
        let [mine, _] = self.t.was;
        let (pa, pb) = (self.p(self.i), self.p(self.j));
        let body = if mine.hunger >= HUNGRY {
            Some("hunger")
        } else if mine.fatigue >= TIRED {
            Some("fatigue")
        } else if mine.strain >= SORE {
            Some("strain")
        } else {
            None
        };
        let mut topics = vec![];
        if let Some(sky) = self.sky() {
            topics.push(sky);
        }
        if !pa.dislikes.is_empty() {
            topics.push("dislikes");
        }
        if !pa.task.is_empty() {
            topics.push("task");
        }
        let topic = match body {
            Some(body) if topics.is_empty() || self.roll(31, 10) < 7 => body,
            _ if topics.is_empty() => "plain",
            _ => topics[self.roll(32, topics.len())],
        };
        let open = match topic {
            "hunger" => self.say(33, &["I've had nothing to eat for hours, {you}.", "I'm that hungry I can't think straight."]),
            "fatigue" => self.say(33, &["I'm dead on my feet, {you}.", "I could sleep standing up."]),
            "strain" => self.say(33, &["My back's gone after today.", "My arms are finished, {you}. All that lifting."]),
            "wind" => self.say(33, &["Listen to that wind.", "I'm sick of this wind, {you}."]),
            "rain" => self.say(33, &["This rain. Nothing dries.", "Rain again. My boots haven't been dry in days."]),
            "snow" => self.say(33, &["More snow. I've had enough of it.", "I'm tired of digging out the step."]),
            "fog" => self.say(33, &["This fog gets into everything.", "I hate this fog. You can't see who's coming."]),
            "cold" => self.say(33, &["I can't get warm today.", "This cold goes right through me."]),
            "dislikes" => self.say(
                33,
                &[
                    "It's the {mydislikes}. I've had my fill of {mydislikes}.",
                    "{Mydislikes}, again. Every week the same.",
                    "You know what I can't take? {Mydislikes}.",
                ],
            ),
            "task" => self.say(
                33,
                &[
                    "If I have to {mytask} one more day this week, {you}, I'll walk into the sea.",
                    "Nobody else will {mytask}, so it's me again.",
                    "I'm sick of having to {mytask}, {you}. There, I've said it.",
                ],
            ),
            _ => self.say(33, &["It's been one of those days, {you}.", "Nothing's gone right today."]),
        };
        let reply = if self.cool() {
            self.say(34, &["We all have our days.", "You'll live, {me}.", "So you keep saying."])
        } else if topic == "dislikes" && pb.likes == pa.dislikes {
            self.say(34, &["I like {likes}, myself."])
        } else if topic == "dislikes" && pb.dislikes == pa.dislikes {
            self.say(34, &["Don't I know it.", "You and me both, {me}."])
        } else {
            match topic {
                "hunger" => self.say(34, &["Go and eat, then. I'll not keep you.", "Then eat something, {me}."]),
                "fatigue" => self.say(34, &["Then go to bed, {me}.", "Sit down a minute, at least."]),
                "strain" => self.say(34, &["Sit down a minute, then.", "You should have asked for a hand."]),
                "wind" => self.say(34, &[
                    "Mind the door when you open it.",
                    "I can barely hear you over it.",
                    "I keep waiting for it to take the roof off.",
                ]),
                "rain" => self.say(34, &[
                    "Stuff some paper in your boots. Draws the damp out.",
                    "Even my spare socks are wet.",
                ]),
                "snow" => self.say(34, &[
                    "By the time you put the shovel away you need it again.",
                    "Leave a little on the steps. Better than bare ice.",
                ]),
                "fog" => self.say(34, &[
                    "I knew it was you by the sound of your feet.",
                    "Makes the whole island feel about six feet across.",
                ]),
                "cold" => self.say(34, &[
                    "Come a bit closer, then.",
                    "I could do with a hot drink myself.",
                ]),
                "task" => self.say(
                    34,
                    &[
                        "You do it too well, {me}. That's your trouble.",
                        "Leave it a day and see who notices.",
                        "Say the word and I'll take a turn at it.",
                        "That's rough, {me}.",
                    ],
                ),
                "dislikes" => self.say(
                    34,
                    &[
                        "You're on the wrong island for that, {me}.",
                        "There's no getting away from it here.",
                        "It never bothered me. But I can see it bothers you.",
                    ],
                ),
                _ => self.say(34, &["That's rough, {me}.", "Tomorrow's another one.", "It'll ease. Give it a day."]),
            }
        };
        (open, reply)
    }

    /// Keep a question and its answer together, including when the listener
    /// is too shy to take the compliment.
    fn exchange(&self, salt: u64, pairs: &[(&str, &str)]) -> (String, String) {
        let (open, reply) = pairs[self.roll(salt, pairs.len())];
        (self.fill(open), self.fill(reply))
    }

    // A personal experiment ("try potato bread") isn't a technique to
    // teach someone else or a regular duty the island depends on.
    fn routine_task(&self) -> bool {
        let task = &self.p(self.j).task;
        !task.is_empty() && !task.starts_with("try ") && !task.starts_with("learn ")
    }

    fn appreciate(&self) -> (String, String) {
        let pb = self.p(self.j);
        let quiet = pb.social < 45;
        if let Some(deed) = self.old_memory(true) {
            let open = format!("I still remember when you {}.", deed.trim_end_matches('.'));
            let reply = if self.cool() {
                "That was a long time ago, {me}."
            } else if quiet {
                "You remember that? I didn't think you would."
            } else {
                "And I'd do it again, {me}."
            };
            return (open, self.fill(reply));
        }
        if self.cool() && self.routine_task() && self.roll(44, 4) != 0 {
            let place = self.sim.s.data.rooms[pb.job].spoken();
            let open = match self.roll(42, 4) {
                0 => format!("I hope they know what you're worth at {place}."),
                1 => format!("What would they do without you at {place}?"),
                2 => self.fill("I wouldn't know where to start if I had to {task}."),
                _ => self.fill("I'm glad it's you they trust to {task}, {you}."),
            };
            let reply = if self.t.was[1].strain >= 120 {
                self.say(45, &["Today I'd settle for a chair.", "I could use a day off, {me}."])
            } else if quiet {
                self.say(45, &["I'd rather talk about something else.", "It's just a job, {me}.", "Please don't make a fuss."])
            } else {
                self.say(45, &["Are you working up to asking me a favor?", "Tell them that, {me}.", "Well, I'm glad somebody thinks so."])
            };
            return (open, reply);
        }
        let pairs: &[(&str, &str)] = if self.cool() {
            &[
                ("I'm glad I caught you, {you}.", "Well, you've got me for a minute."),
                ("I like talking to you, {you}.", "Even when I'm in a mood like this?"),
                ("It's good to see you, {you}.", "I wish you'd caught me on a better day."),
            ]
        } else if self.kin() && self.roll(43, 2) == 0 {
            &[
                ("I like coming home and hearing your voice, {you}.", "Even when I'm asking whose boots those are?"),
                ("You keep the place going. I do notice.", "Then you'll know where the broom is, {me}."),
                ("Sometimes I think how quiet home would be without you.", "I'm taking that as a compliment."),
            ]
        } else if self.routine_task() && self.roll(44, 3) > 0 {
            if self.t.was[1].strain >= 120 {
                &[
                    ("You make it look easy to {task}.", "Try telling my shoulders that, {me}."),
                    ("I don't know how you manage to {task}.", "Today? A little at a time."),
                ]
            } else if quiet {
                &[
                    ("We'd be lost if you didn't {task}, {you}.", "I like doing my bit. That's all."),
                    ("Nobody else can {task} quite like you.", "You think so? I've been trying."),
                    ("I'd like to see how you {task} sometime.", "Only if you don't stand over me watching."),
                ]
            } else {
                &[
                    ("Who taught you to {task} like that?", "Are you after a lesson, {me}?"),
                    ("We'd be lost if you didn't {task}, {you}.", "Say that a bit louder so everyone can hear."),
                    ("I wish I could {task} half as well as you.", "Half as well would do. I could have afternoons off."),
                    ("You make it look easy to {task}.", "Good. That's taken some practice."),
                ]
            }
        } else if self.sim.friends(self.i, self.j) {
            &[
                ("You're the one I look for in a crowd, {you}.", "And here I am. You all right, {me}?"),
                ("I can be quiet with you. I like that.", "We could try it now, if you'd like."),
                ("Do you know what I like about you? You listen.", "Go on. I'm listening."),
                ("Seeing you always helps, {you}.", "That goes both ways, {me}."),
            ]
        } else if quiet {
            &[
                ("I'm glad we got a minute together, {you}.", "Me too. I never know how to start."),
                ("You're good company, {you}.", "Even when I hardly say a word?"),
                ("I like the way you listen, {you}.", "I like what you have to say."),
            ]
        } else {
            &[
                ("It's easy to talk to you, {you}.", "I've got time for you, {me}."),
                ("I like running into you, {you}.", "Well, let's keep doing it."),
                ("You put me in a good mood, {you}.", "And now you've put me in one."),
                ("You know how to put people at ease.", "You should see how nervous I get, {me}."),
            ]
        };
        self.exchange(42, pairs)
    }

    fn disagree(&self) -> (String, String) {
        let (pa, pb) = (self.p(self.i), self.p(self.j));
        let (wa, wb) = (
            self.sim.believed_wind(self.i, self.now + 240),
            self.sim.believed_wind(self.j, self.now + 240),
        );
        let heard = |x| self.sim.get(x).heard > 0 && self.p(x).machine.is_none();
        let (open, reply) = if !pa.dislikes.is_empty() && pa.dislikes == pb.likes {
            (
                self.say(51, &["Must it always be {likes} with you?", "I could do without the {likes}, {you}."]),
                self.say(52, &["It keeps me sane. You should try it.", "Nobody's making you listen."]),
            )
        } else if let Some(deed) = self.old_memory(false) {
            (
                format!("I haven't forgotten that you {deed}."),
                self.say(52, &["Are we still on that?", "That was a long time ago, {me}."]),
            )
        } else if heard(self.i) && heard(self.j) && wa.abs_diff(wb) >= 8 {
            (
                format!("It'll blow {wa} km/h before long. Mark me."),
                // "No more than that" only when the answer is the lower figure.
                if wb < wa { format!("I heard {wb}. No more than that.") } else { format!("I heard {wb}. You're selling it short.") },
            )
        } else if !pa.likes.is_empty() && !pb.likes.is_empty() && pa.likes != pb.likes && self.roll(53, 2) == 0 {
            (
                self.say(51, &["Give me {mylikes} over {likes}, any day of the week.", "I'll never see what you get out of {likes}."]),
                self.say(52, &["You've never given {likes} a fair try.", "And I'll never understand {mylikes}."]),
            )
        } else if !pb.task.is_empty() {
            (
                self.say(
                    51,
                    &[
                        "You'd do better to {task} first thing, not leave it.",
                        "That's not how I'd {task}, {you}.",
                        "You take too long to {task}. There's a quicker way.",
                        "You make hard work of having to {task}, {you}.",
                    ],
                ),
self.say(
                    52,
                    &[
                        "I've done it my way for years.",
                        "Then it's lucky it's my job and not yours.",
                        "You do yours and I'll do mine.",
                        "Show me a better way and I'll use it.",
                    ],
                ),
            )
        } else {
            (
                self.say(51, &["I don't see it your way, {you}.", "You're wrong about that, you know."]),
                self.say(52, &["Then we see it differently.", "We'll see who's right."]),
            )
        };
        let tail = if self.cool() {
            self.say(54, &[" And that's all I'll say.", " Leave it, {me}.", ""])
        } else if self.warm() {
            self.say(54, &[" Ha. We'll never settle that one.", "", ""])
        } else {
            String::new()
        };
        (open, reply + &tail)
    }

    /// A remark pointed enough for the listener to remember word for word.
    fn sharp_word(&self) -> (String, String) {
        let other = self.p(self.j);
        let (remark, reply) = match self.roll(71, 6) {
            0 if !other.task.is_empty() => (
                "How long can it take to {task}?",
                "Longer when somebody stands over me counting the minutes.",
            ),
            1 if !other.task.is_empty() => (
                "Even I could {task} with my eyes shut.",
                "I'd quite like to see you try.",
            ),
            2 if !other.likes.is_empty() => (
                "Please tell me we're going to talk about something besides {likes}.",
                "I was going to ask how you were.",
            ),
            3 if !other.likes.is_empty() => (
                "Some of us haven't got all day for {likes}.",
                "It's the one thing I make time for.",
            ),
            4 => (
                "Do you ever listen or do you just wait for your turn?",
                "Go on. I'm listening. What else is wrong with me?",
            ),
            _ => (
                "I'd get more sense out of a boot.",
                "Well, there's two at your feet. Take your pick.",
            ),
        };
        (self.fill(remark), reply.into())
    }

    fn take_back(&self, words: &str) -> Vec<Line> {
        let open = self.say(74, &[
            "I keep hearing myself say it, {you}. I'm sorry.",
            "I was out of line, {you}. I'm sorry.",
            "I've been hoping I'd see you. I owe you an apology.",
        ]);
        let mut lines = vec![Line { who: self.i, text: open }];
        if !self.t.accepted {
            lines.push(Line {
                who: self.j,
                text: format!("You said, “{words}” I haven't forgotten. Give me a little longer."),
            });
            return lines;
        }
        let (reply, answer, close) = match self.roll(75, 3) {
            0 => (
                format!("You mean when you said, “{words}” Right?"),
                "That's the one. It sounded funny in my head.",
                "Well, keep it in there next time.",
            ),
            1 => (
                format!("You said, “{words}” I had a whole speech ready for you."),
                "I can stand here and take it.",
                "No, you've gone and spoiled it. Apology accepted.",
            ),
            _ => (
                format!("You said, “{words}” Did you mean it?"),
                "No. I wanted to hurt your feelings. I'm sorry I did.",
                "You did. I'm glad you came back.",
            ),
        };
        lines.extend([
            Line { who: self.j, text: reply },
            Line { who: self.i, text: answer.into() },
            Line { who: self.j, text: close.into() },
        ]);
        lines
    }

    /// The falling-out is the exchange itself. A routine answer followed by
    /// an unrelated outburst can make the listener look like the aggressor.
    fn quarrel(&self, over: Over) -> Vec<Line> {
        let (open, reply, retort, end) = if over == Over::Unpaid {
            let open = if let Some(room) = self.t.was[1].favor_room {
                format!("I helped you at {}. How long do I have to wait for my turn?",
                    self.sim.s.data.rooms[room].spoken())
            } else {
                self.say(86, &[
                    "It's been a week at least, {you}. You still owe me a hand.",
                    "When you needed help I dropped everything. Where's my half hour?",
                ])
            };
            if self.t.was[1].strain >= SORE || self.t.was[1].act == Work {
                (open, "Look at me. When am I supposed to fit you in?",
                 "That's what I should have said to you.", "Next time, do.")
            } else {
                (open, "I thought you did it because you wanted to.",
                 "I did. I thought you'd want to, too.", "Well, you can stop waiting.")
            }
        } else {
            let (open, reply) = self.sharp_word();
            let (retort, end) = if self.p(self.j).social < 45 {
                ("Oh, come on. Can't you take a joke?", "I can. I just don't want to hear another one from you.")
            } else if self.roll(87, 2) == 0 {
                ("What? I'm only saying what everyone thinks.", "Everyone? Go and talk to them, then.")
            } else {
                ("You should hear what I kept to myself.", "Keep the rest. I'm done.")
            };
            return self.four(open, reply, retort, end);
        };
        self.four(open, reply.into(), retort, end)
    }

    fn four(&self, open: String, reply: String, answer: &str, close: &str) -> Vec<Line> {
        vec![
            Line { who: self.i, text: open },
            Line { who: self.j, text: reply },
            Line { who: self.i, text: answer.into() },
            Line { who: self.j, text: close.into() },
        ]
    }

    fn revisit_quarrel(&self, speaker: Id, line: &RiftLine) -> Vec<Line> {
        let started = speaker == self.i;
        let over = line.over;
        let words = &line.words;
        if let Some(last) = line.refused_by {
            let came_back = last == self.i;
            if !self.t.accepted {
                // Once the listener has already heard the apology, let
                // them stop a second attempt before it gets going.
                let (open, reply) = if self.t.aid.is_some() {
                    let replies = [
                        "Please don't. I need the time to myself.",
                        "I know you're trying, {me}. Let me do this alone.",
                        "I can't work beside you yet.",
                    ];
                    (self.peace_offer(), self.fill(replies[line.refusals as usize % replies.len()]))
                } else if came_back {
                    self.exchange(90, &[
                        ("I'm sorry I sent you away, {you}. Can we talk now?", "Now it's me who needs a little time."),
                        ("I should have heard you out.", "You had your chance, {me}."),
                    ])
                } else {
                    let pairs = [
                        ("Any chance we could start again?", "Please stop asking, {me}."),
                        ("Is it still too soon, {you}?", "It is. Thank you for asking."),
                        ("I won't stay. I just wanted to see how you were.", "Better. Still not up to talking."),
                    ];
                    let (a, b) = pairs[line.refusals as usize % pairs.len()];
                    (self.fill(a), self.fill(b))
                };
                return vec![Line { who: self.i, text: open }, Line { who: self.j, text: reply }];
            }
            let (open, reply) = if came_back {
                self.exchange(90, &[
                    ("I sent you away. I wish I'd asked you to stay.", "Well, I'm here now."),
                    ("I'd like to take you up on that talk, {you}.", "I was hoping you would."),
                ])
            } else {
                self.exchange(90, &[
                    ("Is now any better, {you}?", "Yes. I'm sorry I kept you waiting."),
                    ("Would you mind if I stayed a minute?", "I think we could both use that."),
                ])
            };
            let answer = if self.t.aid.is_some() {
                self.peace_offer()
            } else if over == Over::Unpaid {
                "Can we sort out that favor and still be on speaking terms?".into()
            } else if started {
                "No more cheap shots. I'm sorry I hurt you.".into()
            } else {
                "I want us to be able to laugh together again.".into()
            };
            let end = if self.t.aid.is_some() {
                "Yes, please. It'll be good to work together again."
            } else if over == Over::Unpaid {
                "Of course. Let's start with the speaking part."
            } else if started {
                "Thank you. I've missed this."
            } else {
                "Me too. Just give me a minute to remember a decent joke."
            };
            return self.four(open, reply, &answer, end);
        }
        let (open, reply) = if started {
            let open = if over == Over::Unpaid {
                self.say(88, &["I had a right to ask for that favor back. I hate how I asked.",
                    "I'm sorry, {you}. I turned a favor into a fight."])
            } else {
                self.say(88, &["I keep wishing I could take back what I said, {you}.",
                    "I've been trying to think of a decent excuse. There isn't one. I'm sorry."])
            };
            (open, format!("You said, “{words}” I can still hear you."))
        } else {
            let open = format!("You said, “{words}” Remember?");
            let reply = if over == Over::Unpaid {
                "I do. I was tired of waiting."
            } else {
                "Yes. I wish I hadn't."
            };
            (open, reply.into())
        };
        let answer = if self.t.aid.is_some() {
            self.peace_offer()
        } else {
            match (over, started) {
                (Over::Words, true) => "It was cruel. I'm sorry I said it.",
                (Over::Words, false) => "I didn't come to have it out again. I miss talking to you.",
                (Over::Unpaid, true) => "I don't want us to fall out over half an hour.",
                (Over::Unpaid, false) => "I still owe you. I'm sorry I made you chase me for it.",
            }.into()
        };
        let close = if !self.t.accepted {
            self.say(89, &["I can't do this yet. Please give me some time.", "I heard you. That's all I can manage today."])
        } else if self.t.aid.is_some() {
            self.say(89, &["Yes. Come on, I'll show you where I got to.", "I'd like that. Stay a bit after, too?"])
        } else {
            self.say(89, &["I've missed you too much to stay angry. Come here.", "Can we start over? Hello, {me}.",
                "I'm glad you came. We're all right."])
        };
        self.four(open, reply, &answer, &close)
    }

    fn peace_offer(&self) -> String {
        if self.t.aid.is_some_and(|(_, _, repaid)| repaid) {
            self.say(61, &[
                "I'm sorry, {you}. I still owe you a hand. Can I start now?",
                "You came through for me and I left you waiting. I'm sorry. Let me do my share.",
            ])
        } else {
            self.say(61, &[
                "I came to say sorry, {you}. You look worn out. Can I stay and help?",
                "I'm sorry about the other day. I can give you half an hour, if you'll have me.",
            ])
        }
    }

    fn amends(&self) -> (String, String) {
        if self.t.aid.is_some() {
            return (self.peace_offer(), self.say(62, &[
                "I'd like that. I missed having you around.",
                "All right. We're square, you hear?",
                "You know, I nearly told you to go away. I'm glad you came.",
            ]));
        }
        if self.t.intent == "apologize" {
            (
                self.say(61, &["I've been short with you lately, {you}. I'm sorry.", "I owe you an apology, {you}."]),
                self.say(62, &["It's forgotten.", "Thank you. Let's leave it there."]),
            )
        } else {
            (
                self.say(61, &["About what I said. I was wrong, {you}.", "I've been carrying it around, {you}. I'm sorry."]),
                self.say(62, &["I said my share too. Let's put it down.", "I'm glad you came, {me}. It's done with."]),
            )
        }
    }

    fn help(&self) -> (String, String) {
        let Some((helper, recipient, repaying)) = self.t.aid else {
            return self.greet();
        };
        let worn = self.t.was[usize::from(recipient == self.j)].strain;
        let b = self.t.was[1];
        let quiet = self.p(self.j).social < 45;
        let friends = self.sim.friends(self.i, self.j);
        // Sharing the strain takes half an hour. Only a consignment
        // guarantees there's a physical load for both of them to lift.
        let pairs: &[(&str, &str)] = if self.t.stacking {
            &[
                ("Split the rest of those bags with you?", "Gladly. Take the far end."),
                ("How many more bags, {you}?", "I stopped counting. Grab an end, will you?"),
                ("You lift. I'll stack. Deal?", "Deal, {me}. Mind your fingers."),
            ]
        } else if helper != self.i {
            if repaying {
                &[
                    ("I could use that hand back, {you}. I'm beat.", "You got me out of a hole. Of course I'll help."),
                    ("Time to return the favor, {you}?", "Is it my turn already? Come on then."),
                    ("Can I call in that favor? I'm running on fumes.", "Yes, {me}. Leave the worst of it to me."),
                ]
            } else if self.cool() {
                &[
                    ("I can't finish this alone. Can you spare a minute?", "Half an hour. Then you're on your own."),
                    ("I'm stuck, {you}. I need help.", "All right. Show me where to start."),
                ]
            } else if friends {
                &[
                    ("How much do you love me, {you}?", "Enough to help. What have you got me into?"),
                    ("I'm trying to think of a nice way to ask for help.", "That'll do, {me}. I'm in."),
                    ("I need a friend with a strong back, {you}.", "You'll have to settle for me."),
                ]
            } else if worn >= SORE {
                &[
                    ("My arms are giving out. Will you help me?", "Of course, {me}. Give yourself a minute."),
                    ("I hurt all over, {you}. Can you take a turn?", "Yes. Show me what to do."),
                ]
            } else {
                &[
                    ("I thought I could do this myself, {you}. I was wrong.", "Well, there are two of us now."),
                    ("Have you got half an hour, {you}? I'm struggling.", "I'm glad you asked. Where do I start?"),
                    ("Could you pitch in, {you}? I'm slowing down.", "All right, {me}. You set the pace."),
                    ("Is it too late to ask for a hand?", "You're in luck, {me}. I've got half an hour."),
                ]
            }
        } else if repaying {
            // Some debts predate play. Don't guess where they began.
            if self.cool() {
                &[
                    ("Let me help, {you}. Then we're square.", "All right. And that's the end of it."),
                    ("I owe you, {you}. Where do I start?", "Here. We can work without talking."),
                    ("I'd like to get this debt off my back.", "Then give me half an hour, {me}."),
                ]
            } else if worn >= 120 {
                &[
                    ("You took over when I needed it, {you}. My turn.", "Thank you. I was running on fumes."),
                    ("You look about how I felt when you helped me.", "Then you know how glad I am to see you, {me}."),
                    ("I'm paying you back before you wear yourself out.", "Just in time, {me}."),
                ]
            } else if quiet {
                &[
                    ("I owe you a hand, {you}.", "I was hoping you'd remember."),
                    ("You got me through it. My turn.", "I won't argue with that, {me}."),
                    ("You helped me out once. How about I help you?", "I didn't do it to get anything back. But yes, please, {me}."),
                ]
            } else {
                &[
                    ("Let me pay you back while I've got the chance, {you}.", "Only if you stay and talk to me while we work."),
                    ("I'm here to settle up, {you}. Put me to work.", "Come on then, let's see what you're worth."),
                    ("You didn't think I'd let you do this alone after you helped me?", "I was rather hoping you wouldn't, {me}."),
                    ("What would half an hour of my time be worth, {you}?", "Exactly what you owe me. Funny, that."),
                ]
            }
        } else if self.cool() {
            &[
                ("Can I help, {you}?", "If you like. Just let me show you how first."),
                ("Need a hand?", "Yes, but spare me the advice, {me}."),
                ("I can help if you want, {you}.", "All right. Let's get it over with."),
            ]
        } else if worn >= 120 {
            &[
                ("You look done in, {you}. Let me help.", "Thank you, {me}. I was flagging."),
                ("Give me the hard part, {you}. You've done enough.", "Oh, my shoulders could kiss you."),
                ("How long were you going to keep that up?", "Until somebody took pity on me. You're it, {me}."),
            ]
        } else if b.owes {
            if let Some(room) = b.favor_room {
                let place = if room == self.sim.get(self.i).room {
                    "here".to_owned()
                } else {
                    format!("at {}", self.sim.s.data.rooms[room].spoken())
                };
                return if quiet {
                    (self.fill("Can I help again, {you}?"),
                     format!("Please. I still owe you for helping me {place}."))
                } else {
                    (format!("Shall we team up like we did {place}?"),
                     self.fill("Yes, but let me do the hard part this time, {me}."))
                };
            }
            &[
                ("Want another hand, {you}?", "Yes, but at this rate I'll never catch up with you."),
                ("Still room for me, {you}?", "Yes. And I know, I still owe you from last time."),
                ("Can I help again?", "Are you sure, {me}? I haven't paid you back yet."),
            ]
        } else if friends {
            &[
                ("I can help. I take payment in gossip.", "Deal, {me}."),
                ("Move over, {you}. I'm helping.", "I was wondering when you'd turn up."),
                ("Want a hand or just the company?", "Both, if you're offering, {me}."),
            ]
        } else if b.familiar == 0 && !self.neighbours() {
            &[("I'm {me}. Could you use some help?", "I'm {you}. And yes, please.")]
        } else if b.act == Act::Work && self.routine_task() {
            &[
                ("Need a hand, {you}? I've got half an hour.", "Yes, I've still got to {task}. Come here."),
                ("Can I help, {you}? You'll have to show me how.", "Ever had to {task}? You're about to learn."),
                ("Is there a bit I can do, {you}?", "Yes. Give me a minute to show you how I {task}."),
            ]
        } else if self.kin() {
            &[
                ("What needs doing, {you}?", "Pick the bit you like least. I'll do that one."),
                ("Let's get this done together, {you}.", "All right. No wandering off halfway through."),
                ("If we split this, we both get a break.", "Sold. You start, {me}."),
            ]
        } else if self.outdoor && self.sky().is_some() {
            &[
                ("Rather have two of us out in this, {you}?", "Yes. Let's get it done and get inside."),
                ("Give me a job, {you}. Something to keep me warm.", "Come on then. Keep up with me."),
            ]
        } else if quiet {
            &[
                ("Could you use a hand, {you}?", "I'd be glad of it, {me}."),
                ("Mind if I help?", "Mind? I was trying to work up the nerve to ask, {me}."),
                ("Got a job for me, {you}?", "Yes. Here, it's easier to show you."),
                ("I'll work alongside you for a bit, if you like.", "I'd like that, {me}."),
            ]
        } else {
            &[
                ("I've got half an hour. Where do you want me?", "Right here, {me}. I'll show you."),
                ("How about we split this between us?", "I like your arithmetic, {me}."),
                ("Can I do anything to help, {you}?", "Yes, come and join me. Thanks."),
                ("Two of us would be quicker, {you}.", "Depends how much we talk. Let's try it."),
                ("Which bit do you want me to do, {you}?", "How about we take turns? You go first."),
            ]
        };
        self.exchange(73, pairs)
    }

    /// Both remember where the roles were reversed. Only expand an ordinary
    /// offer when nothing else needs the floor (a warning, a handover, etc.).
    fn return_favor(&self, room: Id) -> Vec<Line> {
        let place = self.sim.s.data.rooms[room].spoken();
        let same = room == self.sim.get(self.i).room;
        let open = if same {
            self.say(78, &[
                "Last time you gave me a hand, we were right here.",
                "This is where you helped me out, remember?",
            ])
        } else {
            [format!("Remember giving me a hand at {place}?"),
             format!("I've been thinking about how you helped me at {place}.")][self.roll(78, 2)].clone()
        };
        let (reply, offer, close) = if self.cool() {
            ("Are we still counting?", "I am. Let me help and we'll be even.", "All right. Then drop it.")
        } else if self.t.was[1].strain >= 120 {
            ("I could use a bit of that luck myself.", "Here, let me take over.", "Oh, thank you. My arms are shaking.")
        } else if self.sim.friends(self.i, self.j) {
            ("I thought we didn't keep score.", "We don't. Move over and let me help.", "All right. But I'm winning.")
        } else if same && self.roll(79, 2) == 0 {
            ("Funny how that works.", "Shall we swap places this time?", "Yes, please. I like this side better.")
        } else if self.p(self.j).social < 40 {
            ("It was nothing.", "It wasn't nothing to me. Let me help you today.", "I'd like that, {me}.")
        } else if self.roll(80, 2) == 0 {
            ("Don't tell me you need me again.", "Other way round. I've come to lend a hand.", "Oh! Sorry. Yes, please.")
        } else {
            ("You'd have done the same for me.", "That's what I'm here for.", "Well, come on then, {me}.")
        };
        vec![
            Line { who: self.i, text: open },
            Line { who: self.j, text: self.fill(reply) },
            Line { who: self.i, text: self.fill(offer) },
            Line { who: self.j, text: self.fill(close) },
        ]
    }

    fn refused(&self) -> (String, String) {
        let [_, b] = self.t.was;
        let open = match self.t.intent {
            "greet" => self.say(81, &["{hello}, {you}."]),
            "chat" => self.say(81, &["Have you a minute, {you}?", "{you}. Got time for a word?"]),
            "question" => self.say(81, &["Can I ask you something, {you}?"]),
            "complain" => self.say(81, &["You won't believe the day I've had.", "{you}, I have to tell someone."]),
            "belated birthday" => self.say(81, &["Can we talk about the birthday supper?"]),
            "appreciate" => self.say(81, &["I wanted to say something, {you}."]),
            "disagree" => self.say(81, &["I've a bone to pick with you, {you}."]),
            "offer help" if self.t.stacking => self.say(81, &["Split those bags with you?"]),
            "offer help" if !self.t.cold => {
                let pairs: &[(&str, &str)] = if self.t.was[0].owes {
                    &[
                        ("Can I pay you back now, {you}?", "Save it for when I really need you."),
                        ("I still owe you a hand. How about now?", "Another day, {me}. I'm nearly done."),
                    ]
                } else if b.act == Act::Work && self.routine_task() {
                    &[
                        ("Would a second pair of hands help, {you}?", "It's quicker to {task} on my own."),
                        ("Can I pitch in, {you}?", "I'd have to teach you to {task}. Maybe another day."),
                    ]
                } else {
                    &[
                        ("Want a hand with that, {you}?", "Thanks, but I'd rather finish it myself."),
                        ("Let me help with that.", "I can manage, {me}."),
                        ("Room for two, {you}?", "Barely room for one. Thanks, though."),
                        ("Can I take a turn, {you}?", "I want to see if I can do it myself."),
                    ]
                };
                return self.exchange(81, pairs);
            }
            "offer help" => self.say(81, &["Want a hand with that, {you}?"]),
            "request help" => self.say(81, &["Could you lend me a hand, {you}?"]),
            "make amends" if self.t.aid.is_some() => self.peace_offer(),
            "make amends" | "apologize" => self.say(81, &["Can we talk, {you}? About the other day."]),
            _ => self.say(81, &["{you}."]),
        };
        let reply = if self.t.intent == "make amends" {
            self.say(82, &["It's too soon, {me}.", "I'm not ready to hear it."])
        } else if self.t.cold {
            self.say(82, &["I've nothing to say to you, {me}.", "Not you. Not today."])
        } else if matches!(self.t.intent, "offer help") {
            self.say(82, &["Thanks, but I'd rather finish it myself.", "I can manage, {me}."])
        } else if self.t.intent == "greet" {
            if b.act == Act::Work && !self.p(self.j).task.is_empty() {
                self.say(82, &["{hello}. Can't stop, I have to {task}.", "{hello}, {me}. No time today."])
            } else if b.hunger >= HUNGRY {
                self.say(82, &["{hello}. Can't stop, I'm off to eat."])
            } else {
                self.say(82, &["{hello}. Not now, {me}.", "{hello}. I've no time to stand about.", "{me}. Another day."])
            }
        } else if b.act == Act::Work && !self.p(self.j).task.is_empty() {
            self.say(82, &["Not now. I have to {task}.", "Later, {me}. I'm in the middle of this.", "Can it wait? I've to {task}."])
        } else if b.hunger >= HUNGRY {
            self.say(82, &["Not on an empty stomach, {me}.", "Later. I need to eat."])
        } else {
            self.say(82, &["Not just now, {me}.", "Another time.", "I'm not in the mood for talk."])
        };
        (open, reply)
    }

    /// Either speaker may have passed on news. Give a falling-out or a
    /// reconciliation the floor before another report of a routine favor.
    fn gossip(&self, events: &[&Event]) -> Option<(Id, affairs::SpokenNews)> {
        if self.cool() || matches!(self.t.intent, "disagree" | "complain" | "apologize" | "make amends") {
            return None;
        }
        events.iter().filter_map(|e| {
            let Payload::Tell { tale, who, other, blame, believed, .. } = e.payload else {
                return None;
            };
            let listener = if e.actor == self.i { self.j } else { self.i };
            if e.peer != Some(listener) || who == listener || other == listener {
                return None;
            }
            let priority = match tale {
                Tale::Quarrel | Tale::Amends => 3,
                Tale::Gift | Tale::Friends => 2,
                // Let the person helped tell it, or someone who knows
                // the listener has a friend in the story.
                Tale::Helped | Tale::Repaid if e.actor == other
                    || self.sim.friends(listener, who) || self.sim.friends(listener, other) => 1,
                _ => return None,
            };
            Some((priority, e.actor, affairs::SpokenNews { tale, who, other, blame, believed }))
        })
        .max_by_key(|(priority, _, _)| *priority)
        .map(|(_, teller, news)| (teller, news))
    }

    /// The one more thing that passed between them, read from the events the
    /// conversation logged about itself. The first listed kind present wins.
    fn aside(&self, event: u64, lines: &mut Vec<Line>) {
        let said: Vec<&Event> = self
            .sim
            .s
            .events
            .iter()
            .rev()
            .take_while(|e| e.id > self.t.before)
            .filter(|e| {
                e.id != event && e.time == self.now && (e.actor == self.i || e.actor == self.j)
            })
            .collect();
        let find = |system: &str, kind: &str| {
            said.iter()
                .rev()
                .find(|e| e.system == system && e.kind == kind)
                .copied()
        };
        let other = |x: Id| if x == self.i { self.j } else { self.i };
        // A change of subject is marked as one: whoever brings up the extra
        // thing either adds it to what they just said or takes a new turn.
        let last = lines.last().map(|l| l.who);
        let lead = |who: Id| -> String {
            if Some(who) == last {
                self.say(95, &["Oh, and", "And listen,", "Oh, and before you go,"])
            } else {
                self.say(95, &["Before I forget,", "While I have you,", "Oh,", "Listen,"])
            }
        };
        let mut add = |who: Id, text: String| lines.push(Line { who, text });
        if let Some(Payload::LostFound {
            thing, owner, venue, moment, finder: Some(finder), witness, ..
        }) = said.iter().find(|e| e.system == "lost").map(|e| &e.payload) {
            // Read newest first. Recognition and hand-back can happen in
            // one conversation, in which case the hand-back gets the lines.
            let what = self.sim.things.name(*thing);
            let place = self.sim.s.data.rooms[*venue].spoken();
            let lead = lead(*finder);
            let reply = match moment {
                FindMoment::Returned => {
                    let mut source = if self.sim.lost_find().is_some_and(|f| f.thing == *thing && f.read_notice()) {
                        format!("I saw your note at {place}. I picked up your {what} there.")
                    } else {
                        format!("I found your {what} at {place}.")
                    };
                    if let Some(w) = witness {
                        source.push_str(&format!(" {} told me who to look for.", self.sim.name(*w)));
                    }
                    let thanks = if what.ends_with("spectacles") {
                        self.say(93, &[
                            "Oh, thank you! I've been squinting at everything.",
                            "Now I can see what I'm reading. Thank you!",
                        ])
                    } else if self.roll(93, 2) == 0 {
                        format!("Oh, thank goodness. I thought I'd never see my {what} again.")
                    } else {
                        "What a relief. Thank you!".into()
                    };
                    // Lead with the hand-back when it would only follow
                    // small talk. Preserve apologies, help and whispers.
                    if self.t.nudged.is_none()
                        && matches!(self.t.intent, "chat" | "greet" | "question" | "appreciate")
                    {
                        lines.clear();
                        if self.i == *owner {
                            lines.push(Line {
                                who: *owner,
                                text: format!("Wait, where did you find my {what}?"),
                            });
                        }
                        lines.push(Line { who: *finder, text: format!("{source} Here you go.") });
                        lines.push(Line { who: *owner, text: thanks });
                        return;
                    }
                    add(*finder, format!("{lead} {source} Here you go."));
                    thanks
                }
                FindMoment::Asked | FindMoment::Named => {
                    let question = match self.roll(97, 3) {
                        0 => format!("do you know who left the {what} at {place}?"),
                        1 => format!("I picked up the {what} at {place}. Do you know whose?"),
                        _ => format!("did you see who had the {what} at {place}?"),
                    };
                    add(*finder, format!("{lead} {question}"));
                    if *moment == FindMoment::Asked {
                        // The same finder may ask half the room in succession.
                        let asked = self.sim.lost_find().map_or(0, |f| f.asked.len());
                        let replies = [
                            "Sorry, I couldn't tell you.",
                            "No idea. Have you asked at the counter?",
                            "I didn't see who it was.",
                            "I wish I knew.",
                            "No, sorry. Good of you to ask around.",
                        ];
                        replies[(*thing as usize + asked) % replies.len()].to_string()
                    } else if *owner == other(*finder) {
                        format!("My {what}! My hands are full just now.")
                    } else {
                        format!("I saw {} set the {what} down.", self.sim.name(*owner))
                    }
                }
                _ => return,
            };
            add(other(*finder), reply);
        } else if let Some(e) = find("lost", "thanked witness").or_else(|| find("lost", "thanked")) {
            let what = e.links.iter().find_map(|link| link.thing)
                .and_then(|t| self.sim.thing(t))
                .map_or_else(|| "things".into(), |r| r.name);
            if e.kind == "thanked witness" {
                add(e.actor, format!("{} I got my {what} back. Thanks for spotting what I left behind.", lead(e.actor)));
                add(other(e.actor), self.say(99, &[
                    "Oh, good! I was wondering how that turned out.",
                    "I remembered seeing you set that down. I'm glad it helped.",
                ]));
                return;
            }
            add(e.actor, format!("{} thanks for getting my {what} back to me.", lead(e.actor)));
            add(other(e.actor), self.say(98, &[
                "Oh, good! I was hoping you'd check there.",
                "Glad to hear it. I'd have wanted someone to do the same for me.",
            ]));
        } else if find("social", "friends").is_some() {
            add(
                self.j,
                if self.kin() {
                    self.say(91, &["It's good, this. We should talk more.", "I'm glad we can talk like this, {me}."])
                } else {
                    self.say(91, &["You know, I'd call us friends by now.", "I'm glad I know you, {me}."])
                },
            );
        } else if let Some(e) = find("social", "quiet word about washing") {
            add(
                e.actor,
                self.fill(
                    ["Don't take this wrong, NAME, but it might be time for a wash.", "A quiet word, NAME. Your clothes are due a wash."]
                        [self.roll(91, 2)],
                )
                .replace("NAME", first(&self.p(other(e.actor)).name)),
            );
            add(other(e.actor), self.say(92, &["That bad? Fair enough.", "I know, I know. It's been a week.", "Is it that obvious?"]));
        } else if let Some(e) = find("objects", "handover").filter(|e| e.detail.contains(" lent ")) {
            let thing = e
                .detail
                .split_once(" lent ")
                .and_then(|(_, rest)| rest.split_once(" to "))
                .map_or("this", |(thing, _)| thing);
            add(e.actor, format!("Here, borrow my {thing}. Bring it back when you're done."));
            add(other(e.actor), self.say(92, &["I'll look after it.", "That'll save me a walk. Thanks."]));
        } else if let Some((teller, story)) = self.gossip(&said) {
            let listener = other(teller);
            // If the only preamble was small talk, let the news be the
            // conversation. Keep the initiator first even when the other
            // person has the story. A visit, favor or apology needs its own
            // words, as does a first introduction from another settlement.
            if self.t.nudged.is_none()
                && matches!(self.t.intent, "chat" | "greet" | "question")
                && (self.t.was[0].familiar > 0 || self.neighbours())
            {
                lines.clear();
                if teller == self.j {
                    let prompt = match story.tale {
                        Tale::Quarrel if teller == story.who || teller == story.other =>
                            self.say(91, &["Are you all right, {you}?", "What's wrong, {you}?"]),
                        Tale::Helped | Tale::Repaid if teller == story.other =>
                            self.say(91, &["How did you get on, {you}?", "Did you manage on your own, {you}?", "How did it go, {you}?"]),
                        _ => self.say(91, &["Any news, {you}?", "What have I missed, {you}?", "What's new with you, {you}?"]),
                    };
                    lines.push(Line { who: self.i, text: prompt });
                }
                let [news, reply] = self.sim.say_aloud(teller, listener, story);
                lines.push(Line { who: teller, text: news });
                lines.push(Line { who: listener, text: reply });
                return;
            }
            let bridge = if story.tale == Tale::Quarrel && (story.who == teller || story.other == teller) {
                self.say(91, &["There's something I should tell you.", "I don't quite know how to say this."])
            } else if story.who == teller || story.other == teller {
                self.say(91, &["There's something I haven't told you.", "I meant to tell you.", "Oh, listen to this."])
            } else {
                format!("{} did you hear?", lead(teller))
            };
            let [news, reply] = self.sim.say_aloud(teller, listener, story);
            add(teller, format!("{bridge} {news}"));
            add(listener, reply);
        } else if let Some(e) = find("pastime", "suggested") {
            let hobby = e.detail.split(" via ").next().unwrap_or("it");
            add(
                other(e.actor),
                [
                    format!("You should try {hobby} sometime. I'll show you how."),
                    format!("Come along for {hobby} one evening. You'd take to it."),
                ][self.roll(91, 2)]
                .clone(),
            );
            add(e.actor, self.say(92, &["Maybe I will.", "I might, at that."]));
        } else if let Some(e) = find("weather", "heard").filter(|e| {
            // The bulletin is passed on in a great many conversations. It is
            // said aloud when it is a warning, or when the talk was easy
            // enough to wander onto the weather.
            e.peer.is_some()
                && self.t.intent != "disagree"
                && (self.sim.believed_wind(e.actor, self.now + 180) >= 50
                    || !self.cool() && self.t.intent == "greet")
        }) {
            let wind = self.sim.believed_wind(e.actor, self.now + 180);
            let teller = other(e.actor);
            let lead = lead(teller);
            add(
                teller,
                if wind >= 50 {
                    [
                        format!("{lead} the bulletin has the wind at {wind} km/h later. I'd tie things down."),
                        format!("{lead} did you catch the bulletin? {wind} km/h on the way. No day for boats."),
                        format!("{lead} it's to blow {wind} km/h later, the bulletin says. Mind yourself out there."),
                    ][self.roll(91, 3)]
                    .clone()
                } else if wind >= 30 {
                    [
                        format!("{lead} the bulletin has the wind at {wind} km/h later. A stiff one."),
                        format!("{lead} they're giving {wind} km/h for later. Fresh, but the boats will go."),
                        format!("{lead} the bulletin says {wind} km/h by and by. Hold on to your hat."),
                    ][self.roll(91, 3)]
                    .clone()
                } else {
                    [
                        format!("{lead} the bulletin has the wind at {wind} km/h later. Quiet enough."),
                        format!("{lead} the bulletin says {wind} km/h. A soft day, for once."),
                        format!("{lead} only {wind} km/h on the bulletin. You could hang washing in that."),
                    ][self.roll(91, 3)]
                    .clone()
                },
            );
            add(
                e.actor,
                if wind >= 50 {
                    self.say(92, &[
                        "I hadn't heard. Thanks for the warning.",
                        "Then I'll bring the washing in.",
                        "That'll keep the boats in. Thanks.",
                        "Again? I'll see to the shutters.",
                    ])
                } else if wind >= 30 {
                    self.say(92, &["I hadn't heard. Thanks.", "I'll take the heavy coat, then.", "I'd missed it. Thanks.", "We've had worse."])
                } else {
                    self.say(92, &["I hadn't heard. Thanks.", "About time we had one.", "Good. I've washing to get out."])
                },
            );
        } else if let Some(e) = find("social", "share").filter(|e| {
            // Where to eat is passed on in a great many conversations. It is
            // worth hearing when the two had heard different or the listener
            // is hungry. Let an offer of help stand on its own.
            let listener = usize::from(other(e.actor) == self.j);
            let hungry = self.t.was[listener].hunger >= 200;
            if self.cool() || self.t.aid.is_some() || self.t.intent == "disagree" {
                false
            } else if e.detail.starts_with("Competing") {
                hungry || self.roll(93, 3) == 0
            } else {
                hungry
            }
        }) {
            let shut = e.detail.contains("closed = true confidence")
                || e.detail.contains("Cafe closed = true");
            let disputed = e.detail.starts_with("Competing");
            add(
                e.actor,
                format!(
                    "{} {}",
                    lead(e.actor),
                    if shut {
                        self.say(91, &["don't bother with the counter today. It's shut.", "the counter's closed, if you were thinking of eating."])
                    } else {
                        self.say(
                            91,
                            &[
                                "the counter's serving, if you've not eaten.",
                                "they're serving at the counter. I was just there.",
                                "you look like you could eat. The counter's open.",
                            ],
                        )
                    }
                ),
            );
            add(
                other(e.actor),
                if disputed && shut {
                    self.say(92, &["Really? I heard it was open."])
                } else if disputed {
                    self.say(92, &["Really? I heard it was shut.", "Since when? I was told it was shut."])
                } else if shut {
                    self.say(92, &["That saves me the walk. Thanks."])
                } else {
                    self.say(92, &["Good to know.", "I'll go over in a bit, then."])
                },
            );
        } else if matches!(self.t.intent, "greet" | "chat" | "question" | "request help")
            && let Some(e) = find("chore", "broken")
            && let Some(doing) = e
                .detail
                .split_once(" broke off ")
                .and_then(|(_, rest)| rest.split(" after ").next())
            && let Some(line) = lines.iter_mut().rev().find(|l| l.who == e.actor)
        {
            line.text = format!(
                "{} {}",
                line.text,
                [
                    format!("I was in the middle of {doing}, but it'll keep."),
                    format!("I was {doing}, but it'll keep."),
                ][self.roll(91, 2)]
            );
        }
    }
}

impl State {
    pub(crate) fn event_mut(&mut self, id: u64) -> Option<&mut Event> {
        let at = self.events.binary_search_by_key(&id, |e| e.id).ok()?;
        self.events.get_mut(at)
    }
}

impl Sim {
    pub(super) fn bearing(&self, x: Id, y: Id) -> Bearing {
        let a = self.get(x);
        let bond = a.bonds.get(&y);
        Bearing {
            act: a.act,
            hunger: a.hunger,
            fatigue: a.fatigue,
            strain: a.strain,
            familiar: bond.map_or(0, |b| b.familiar),
            owes: bond.is_some_and(|b| b.owed > 0),
            // Settlement clears the live debt before the conversation is voiced.
            // A saved public encounter can outlive both the ring entry and
            // the debt, so only use it if its event ID still matches.
            favor_room: bond.and_then(|b| {
                let id = b.favor_event?;
                self.s.event(id).or_else(|| {
                    b.last_revisitable_favor.as_deref().filter(|e| e.id == id)
                }).map(|e| e.room)
            }),
            rift: bond.and_then(|b| b.rift).map(|r| r.event),
            missed_at: bond.and_then(|b| {
                b.missed_favor_at?;
                Some(b.last_revisitable_favor.as_ref()?.room)
            }),
        }
    }

    /// Put words to the conversation `event` between speaker `i` and
    /// listener `j`, and keep them on the event.
    pub(super) fn voice(&mut self, event: u64, i: Id, j: Id, t: &Talked) {
        // Most friction is ordinary grumbling. Only an occasional cutting
        // remark sticks verbatim and can prompt a personal apology later.
        let pointed = t.accepted && matches!(t.intent, "complain" | "disagree")
            && self.get(i).bonds[&j].sharp_at == Some(self.s.clock.now)
            && draw(self.s.seed, i, self.s.clock.now + 74) % 3 == 0;
        let mut lines = if let Some(kind) = t.cleanup {
            let offer = match (kind, t.was[0].owes, t.was[0].favor_room) {
                (_, true, Some(room)) => format!("Remember when you helped me at {}? My turn.",
                    self.s.data.rooms[room].name),
                (_, true, _) => "You covered for me. My turn. Half an hour?".into(),
                (storms::SpellKind::Gale, _, _) => "Did you sleep through that wind? Let me help.".into(),
                (storms::SpellKind::ColdSnap, _, _) => "Still freezing? Here, let me give you a hand.".into(),
            };
            let answer = if !t.accepted {
                "I'd sooner finish it myself."
            } else if t.was[1].strain >= 120 {
                "I was beginning to think I'd be here all night."
            } else if t.was[0].familiar > 0 {
                "Half an hour. Then I'm coming to check your work."
            } else {
                "Here. I'll show you how far I got."
            };
            vec![Line { who: i, text: offer }, Line { who: j, text: answer.into() }]
        } else if t.accepted
            && t.regret.is_none()
            && (matches!(t.intent, "greet" | "chat" | "question" | "appreciate")
                // Someone who walked over to ask, asks.
                || self.wondering(i, j).is_some_and(|m| m.sought)
                    && !matches!(t.intent, "make amends" | "apologize"))
            && self.new_quarrel(i, j, t.before).is_none()
            && let Some(lines) = self.ask_after_absence(event, i, j)
        {
            // One of them was missed somewhere and the other has been
            // meaning to ask (`habits.rs`).
            lines
        } else {
            self.spoken(event, i, j, t, pointed)
        };
        if let Some((id, over)) = self.new_quarrel(i, j, t.before) {
            // An apology that went wrong turned on the third line.
            let at = if t.regret.is_some() { 2 } else { 0 };
            self.edit(i).bonds.get_mut(&j).unwrap().rift_line = Some(Box::new(RiftLine {
                event: id,
                over,
                words: lines[at].text.clone(),
                refused_by: None,
                refusals: 0,
            }));
        } else if t.intent == "make amends" {
            for (x, y) in [(i, j), (j, i)] {
                let bond = self.edit(x).bonds.get_mut(&y).unwrap();
                if t.accepted {
                    bond.rift_line = None;
                } else if let Some(line) = &mut bond.rift_line {
                    line.refused_by = Some(j);
                    line.refusals += 1;
                }
            }
        }
        if pointed {
            self.edit(i).bonds.get_mut(&j).unwrap().sharp_remark =
                Some(Box::new((event, lines[0].text.clone())));
        }
        self.voice_bowl(i, j, t, &mut lines);
        // What came of the talk is told with the words that brought it about.
        let turns: Vec<u64> = self
            .s
            .events
            .iter()
            .rev()
            .take_while(|e| e.id > t.before)
            .filter(|e| {
                e.system == "social"
                    && matches!(e.kind.as_str(), "quarrel" | "friends" | "amends" | "mend" | "feud")
            })
            .map(|e| e.id)
            .collect();
        for id in turns.into_iter().chain([event]) {
            if let Some(e) = self.s.event_mut(id) {
                e.said = lines.clone();
            }
        }
    }

    /// Someone who ate from the other's pot today says so, once
    /// (`kitchen.rs`).
    fn voice_bowl(&mut self, i: Id, j: Id, t: &Talked, lines: &mut Vec<Line>) {
        let now = self.s.clock.now;
        let friendly = matches!(t.intent, "greet" | "chat" | "question" | "appreciate");
        if !t.accepted || !friendly || t.nudged.is_some() || lines.len() > 3 {
            return;
        }
        for (eater, cook) in [(i, j), (j, i)] {
            let Some(bowl) = self.get(eater).bowl else {
                continue;
            };
            if bowl.cook != cook || bowl.told || now.saturating_sub(bowl.at) > 8 * 60 {
                continue;
            }
            let dish = crate::kitchen::dish_name(&self.s.data, bowl.dish);
            let (me, you) = (
                first(&self.name(eater)).to_string(),
                first(&self.name(cook)).to_string(),
            );
            let roll = |salt: u64, n: u64| (draw(self.s.seed, eater * 311 + cook, now + 500 + salt) % n) as usize;
            let favorite = self.favorite_meal(eater) == Some(bowl.dish);
            let said = if favorite {
                [
                    format!("And {you}, that {dish} today. You know how to get round me."),
                    format!("I had your {dish} earlier. Nobody makes it like you do."),
                ][roll(1, 2)]
                .clone()
            } else {
                [
                    format!("I had your {dish} earlier, {you}. It was good."),
                    format!("That {dish} of yours set me up for the day."),
                    format!("Was that your {dish} on the table? I'd have had a second helping."),
                ][roll(1, 3)]
                .clone()
            };
            let answer = [
                format!("There's more where that came from, {me}."),
                "Glad somebody noticed.".to_string(),
                "It was what came in, that's all. But thank you.".to_string(),
            ][roll(2, 3)]
            .clone();
            lines.push(Line { who: eater, text: said });
            lines.push(Line { who: cook, text: answer });
            if let Some(b) = self.edit(eater).bowl.as_mut() {
                b.told = true;
            }
            self.edit(cook).emotion += 4;
            return;
        }
    }

    /// Words for a favor asked for by name (`fabric.rs`): "repairing the
    /// kelp hook-knife".
    pub(super) fn voice_favor(&mut self, event: u64, asker: Id, giver: Id, about: &str, returning: bool) {
        let now = self.s.clock.now;
        let pick = |salt: u64, n: u64| (draw(self.s.seed, asker * 311 + giver, now + 400 + salt) % n) as usize;
        let (me, you) = (first(&self.name(asker)).to_string(), first(&self.name(giver)).to_string());
        let ask = [
            format!("{you}, could I ask a favor? It's about {about}."),
            format!("I need a hand with {about}, {you}. Would you?"),
        ][pick(1, 2)]
        .clone();
        let answer = if returning {
            ["I owe you one anyway. Leave it with me.", "After what you did for me? Of course."][pick(2, 2)].to_string()
        } else {
            [format!("Leave it with me, {me}."), "I can do that. You'll owe me one.".to_string()][pick(2, 2)].clone()
        };
        if let Some(e) = self.s.event_mut(event) {
            e.said = vec![Line { who: asker, text: ask }, Line { who: giver, text: answer }];
        }
    }

    /// Words for the turns of a courtship (`romance.rs`): the asking and
    /// its answer, a first evening and the keepsake given at it, and the
    /// evenings after.
    pub(super) fn voice_romance(
        &mut self,
        event: u64,
        i: Id,
        j: Id,
        kind: &str,
        gift: Option<(Id, String)>,
    ) {
        let now = self.s.clock.now;
        let pick = |salt: u64, xs: &[&str]| {
            xs[(draw(self.s.seed, i * 311 + j, now + 400 + salt) % xs.len() as u64) as usize]
                .replace("{me}", first(&self.name(i)))
                .replace("{you}", first(&self.name(j)))
        };
        let ask = pick(
            1,
            &[
                "I've been meaning to ask, {you}. Could we be more than friends?",
                "{you}, I think about you more than a friend does. I had to say it.",
                "I'd like to walk out with you, {you}. Properly.",
                "{you}, I keep finding reasons to be wherever you are. I'd rather just say why.",
                "Don't laugh, {you}. I've gone soft on you, and I'm tired of hiding it.",
                "I've rehearsed this all week, {you}, and lost every word of it. Will you have me?",
            ],
        );
        let mut lines = match kind {
            "mutual interest" => vec![
                (i, ask),
                (
                    j,
                    pick(
                        2,
                        &[
                            "I was hoping you'd ask.",
                            "I feel the same, {me}. I have for a while.",
                            "Yes. I thought you'd never say it.",
                            "You took your time, {me}. Yes. Of course yes.",
                            "I'd noticed, {me}. I was only waiting to be sure of it.",
                        ],
                    ),
                ),
            ],
            "declined" => vec![
                (i, ask),
                (
                    j,
                    pick(
                        2,
                        &[
                            "I'd rather we stayed friends, {me}. I'm sorry.",
                            "You're dear to me, {me}. But not like that.",
                        ],
                    ),
                ),
                (i, pick(3, &["Then friends it is.", "I had to ask. Forget I said it."])),
            ],
            "first evening" => vec![
                (i, pick(1, &["I wasn't sure you'd come.", "You came. I've been nervous all day."])),
                (
                    j,
                    pick(
                        2,
                        &["I nearly got here an hour early.", "I've been watching the clock since noon."],
                    ),
                ),
            ],
            _ => vec![
                (
                    i,
                    pick(
                        1,
                        &[
                            "Stay a while, {you}. The day can wait.",
                            "I saved the evening for you.",
                            "I'm glad it's you, {you}.",
                        ],
                    ),
                ),
                (
                    j,
                    pick(
                        2,
                        &["I was hoping you'd say that.", "So am I, {me}.", "There's nowhere I'd rather be."],
                    ),
                ),
            ],
        };
        if let Some((giver, thing)) = gift {
            let receiver = if giver == i { j } else { i };
            lines.push((giver, format!("I kept this for you. It's {thing}, from that day out.")));
            lines.push((receiver, pick(4, &["You kept it all this time?", "I'll take good care of it."])));
        }
        if let Some(e) = self.s.event_mut(event) {
            e.said = lines
                .into_iter()
                .map(|(who, text)| Line { who, text })
                .collect();
        }
    }

    fn new_quarrel(&self, i: Id, j: Id, before: u64) -> Option<(u64, Over)> {
        let id = self.get(i).bonds.get(&j)?.rift?.event;
        if id > before && let Payload::Quarrel { over, .. } = self.s.event(id)?.payload {
            return Some((id, over));
        }
        None
    }

    fn spoken(&self, event: u64, i: Id, j: Id, t: &Talked, pointed: bool) -> Vec<Line> {
        let now = self.s.clock.now;
        let room = &self.s.data.rooms[self.get(i).room];
        let c = Cx {
            sim: self,
            t,
            i,
            j,
            now,
            weather: &self.weather(),
            outdoor: room.outdoor,
            variant: 0,
        };
        // Acceptance clears the rift before the apology is voiced.
        if t.intent == "make amends" && let Some(old) = t.was[0].rift {
            for (x, y) in [(i, j), (j, i)] {
                if let Some(line) = self.get(x).bonds.get(&y).and_then(|b| b.rift_line.as_deref())
                    && line.event == old
                {
                    return c.revisit_quarrel(x, line);
                }
            }
        }
        if t.regret.is_none() && let Some((_, over)) = self.new_quarrel(i, j, t.before) {
            return c.quarrel(over);
        }
        if let Some(words) = t.regret {
            let mut lines = c.take_back(words);
            // A separate, unpaid debt can still derail a sincere apology.
            if t.accepted && self.get(i).bonds[&j].rift.is_some() {
                lines.truncate(2);
                lines[1].text = format!("You said, “{words}” Is that what this is about?");
                lines.push(Line { who: i, text: "Yes. But I'm still waiting for that hand you owe me.".into() });
                lines.push(Line { who: j, text: "So that's why you're here. Forget it.".into() });
            }
            return lines;
        }
        if t.intent == "offer help" && t.accepted && !t.stacking
            && t.aid == Some((i, j, true))
            && let Some(place) = t.was[0].missed_at
        {
            let found = if place == self.get(i).room {
                "Caught you this time.".to_owned()
            } else {
                format!("I tried {} first.", self.s.data.rooms[place].spoken())
            };
            let (question, answer, close) = if c.cool() {
                ("You could have left it alone.",
                 "I know. I'd still like to help.",
                 "Fine. Just let me do my bit in peace.")
            } else if t.was[1].strain >= 60 {
                ("You've been looking for me? What's wrong?",
                 "Your arms, by the look of it. My turn to help.",
                 "I'd shake your hand if I could lift mine.")
            } else if t.was[1].act == Work {
                ("Oh no. What do you need this time?",
                 "Nothing! I came to give you a hand for a change.",
                 "Oh. Well, now I feel awful. Here, take half.")
            } else if self.friends(i, j) {
                ("You know where I live, you fool.",
                 "I wanted to catch you before you'd done it all yourself.",
                 "Good timing then. I've barely started.")
            } else if place == self.get(i).room {
                ("How long have you been waiting?",
                 "Long enough to think of a way to pay you back. Move over.",
                 "All right. But next time, give me a shout.")
            } else if c.roll(77, 2) == 0 {
                ("Were you worried I'd come to collect?",
                 "A little. I thought I'd better get here while I can still afford you.",
                 "Lucky you. Two more days and I'd have asked for a boat.")
            } else {
                ("You went all that way to find me?",
                 "You did me a good turn. I wanted to do one back.",
                 "Here I was hoping you'd forgotten. I liked having one in the bank.")
            };
            return vec![
                Line { who: i, text: found },
                Line { who: j, text: question.into() },
                Line { who: i, text: answer.into() },
                Line { who: j, text: close.into() },
            ];
        }
        if pointed {
            let (remark, reply) = c.sharp_word();
            return vec![Line { who: i, text: remark }, Line { who: j, text: reply }];
        }
        let Some((open, reply)) = c.opening() else { return vec![] };
        let mut lines = vec![
            Line { who: i, text: open },
            Line {
                who: j,
                text: reply,
            },
        ];
        if t.accepted {
            if lines[1].text.ends_with(" You?") {
                let mine = t.was[0];
                let text = if lines[1].text.starts_with("Just now") {
                    // Asked back whether they have eaten.
                    if mine.hunger >= 150 {
                        c.say(96, &["Not yet. I'm on my way.", "No, and I can smell it from here."])
                    } else {
                        c.say(96, &["An hour ago.", "I have. I only wondered."])
                    }
                } else if mine.hunger >= HUNGRY {
                    c.say(96, &["Hungry. I'm on my way to eat.", "I'll tell you once I've eaten."])
                } else if mine.fatigue >= TIRED {
                    c.say(96, &["Worn out, if I'm honest.", "Ready for my bed, {you}."])
                } else if mine.strain >= SORE {
                    c.say(96, &["Sore. I've lifted more than my share today."])
                } else {
                    c.say(96, &["Much the same.", "Can't complain.", "Getting by, {you}.", "No worse than yesterday."])
                };
                lines.push(Line { who: i, text });
            }
            c.aside(event, &mut lines);
            if t.intent == "offer help" && t.aid == Some((i, j, true))
                && !t.stacking && t.nudged.is_none() && lines.len() == 2
                && let Some(room) = t.was[0].favor_room
            {
                return c.return_favor(room);
            }
            // Someone sent across town by a thought from nowhere says so.
            if let Some(nudge) = t.nudged {
                use crate::whisper::Nudge;
                let opener = match nudge {
                    Nudge::Visit | Nudge::Feed | Nudge::Yield => c.say(
                        90,
                        &[
                            "You came into my head just now, {you}. So I walked over.",
                            "I don't know why, {you}, but I thought of you and couldn't leave it.",
                            "Something told me to come and find you, {you}.",
                            "I was in the middle of something and there you were, in my head.",
                        ],
                    ),
                    Nudge::Help => c.say(
                        90,
                        &[
                            "Something told me you could use a second pair of hands, {you}.",
                            "I had a feeling you were run off your feet, {you}.",
                        ],
                    ),
                    Nudge::Amends => c.say(
                        90,
                        &[
                            "I couldn't settle, {you}. This thing between us has gone on long enough.",
                            "I've been turning it over all day, {you}. I had to come.",
                        ],
                    ),
                };
                lines.insert(0, Line { who: i, text: opener });
            }
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_history_is_told_in_the_first_person() {
        let told = |s| own_past(s).unwrap();
        assert_eq!(told("Worked aboard the ferry, now a kelp grower"), "I worked aboard the ferry.");
        assert_eq!(told("Former kitchen apprentice, now a medic"), "I was a kitchen apprentice before this.");
        assert_eq!(told("Raised near the harbor, now working as a fisher"), "I was raised near the harbor.");
        assert_eq!(told("Raised her brother Finn after moving east"), "I raised my brother Finn after moving east.");
        assert_eq!(told("Learned the smoke from her mother-in-law"), "I learned the smoke from my mother-in-law.");
        assert_eq!(told("Spends winters teaching"), "I spend winters teaching.");
        assert_eq!(told("Once coordinated storm traffic"), "I once coordinated storm traffic.");
        assert_eq!(told("Longtime island defender and neighbor"), "A longtime island defender and neighbor, that's me.");
        assert_eq!(own_past("Lives in Kettle Reach"), None);
    }

    #[test]
    fn gossip_uses_the_version_told_and_the_listeners_belief() {
        let sim = Sim::new(42, ISLAND);
        let tell = |teller, tale, blame, believed| {
            sim.say_aloud(teller, 2, affairs::SpokenNews {
                tale, who: 0, other: 1, blame, believed,
            })
        };
        for teller in [0, 1] {
            let [line, reply] = tell(teller, Tale::Quarrel, Some(teller), true);
            assert!(line.contains("My doing"));
            assert!(!reply.contains("side of it"));
            let [line, reply] = tell(teller, Tale::Quarrel, Some(1 - teller), false);
            assert!(line.contains("owes the apology"));
            assert!(reply.contains("side of it"));
        }
        assert!(tell(1, Tale::Amends, None, true)[0].contains("and I are speaking again"));
        assert!(tell(0, Tale::Repaid, None, true)[0].starts_with("I owed "));
        assert!(tell(1, Tale::Gift, None, true)[0].contains("gave me"));
        assert!(tell(3, Tale::Friends, None, false)[1].starts_with("I'll believe"));
    }

    #[test]
    fn news_can_open_from_either_side_without_displacing_a_favor() {
        for (teller, listener) in [(0, 1), (1, 0)] {
            let mut sim = Sim::new(42, VILLAGE);
            let mut t = Talked {
                intent: "question",
                accepted: true,
                regret: None,
                before: sim.s.stats.events,
                was: [sim.bearing(0, 1), sim.bearing(1, 0)],
                feelings: [1, 1],
                cold: false,
                aid: None,
                cleanup: None,
                stacking: false,
                nudged: None,
            };
            t.was[0].familiar = 1;
            let talk = sim.log(0, "social", "accepted", Some(1), String::new(), Payload::Failure, vec![]);
            sim.log(teller, "social", "told", Some(listener), String::new(), Payload::Tell {
                tale: Tale::Quarrel, who: teller, other: 2, blame: Some(teller),
                origin: 0, hops: 1, confidence: 60, believed: false, garbled: false, moved: vec![],
            }, vec![talk]);
            let lines = sim.spoken(talk, 0, 1, &t, false);
            assert_eq!(lines.len(), 2 + teller);
            assert_eq!(lines[0].who, 0);
            assert_eq!(lines[1].who, 1);
            assert!(lines[teller].text.contains("My doing"));
            assert!(lines[teller + 1].text.contains("side of it"));

            t.intent = "offer help";
            t.aid = Some((0, 1, false));
            let offer = sim.spoken(talk, 0, 1, &t, false);
            assert_eq!(offer.len(), 4);
            assert!(offer[2].text.contains("My doing"));
        }
    }

    #[test]
    fn a_returned_favor_recalls_the_right_place_after_the_event_expires() {
        let mut sim = Sim::new(42, VILLAGE);
        let (i, j) = (0, 1);
        let room = sim.get(j).room;
        let cafe = sim.s.data.rooms.iter().position(|r| r.name == "Cafe").unwrap();
        assert_ne!(room, cafe);
        sim.edit(j).room = cafe;
        let origin = sim.log(j, "social", "accepted", Some(i), "offer help".into(),
            Payload::Exchange {
                intent: "offer help".into(),
                aid: Some(Aid { helper: j, recipient: i, repayment: false, origin: None,
                    strain_before: 60, relief: 60 }),
                trust_delta: [2; 2],
            }, vec![]);
        let saved = sim.s.events.pop_back().unwrap();
        sim.edit(i).bonds.insert(j, Bond {
            owed: 1,
            favor_event: Some(origin),
            last_revisitable_favor: Some(Box::new(saved)),
            ..Bond::default()
        });
        assert_eq!(sim.bearing(i, j).favor_room, Some(cafe));
        // An earlier public favor mustn't stand in for a more recent one.
        sim.edit(i).bonds.get_mut(&j).unwrap().favor_event = Some(origin + 1);
        assert_eq!(sim.bearing(i, j).favor_room, None);
        sim.edit(i).bonds.get_mut(&j).unwrap().favor_event = Some(origin);

        sim.edit(i).room = room;
        sim.edit(j).room = room;
        sim.s.clock.now = 1440;
        sim.start(j, Personal, room, 90);
        sim.s.clock.now += 15;
        sim.edit(j).mood = 100;
        sim.talk(i, j);
        let talk = sim.s.events.iter().find(|e| e.id > origin && e.system == "social"
            && e.kind == "accepted").unwrap();
        assert_eq!(sim.get(i).bonds[&j].owed, 0);
        assert!(talk.said[0].text.contains("the Cafe"), "{:?}", talk.said);
        assert_eq!(talk.said.iter().map(|l| l.who).collect::<Vec<_>>(), [i, j, i, j]);
    }

    #[test]
    fn a_quarrel_outlives_the_event_and_a_refused_apology() {
        for over in [Over::Words, Over::Unpaid] {
            let mut sim = Sim::new(42, VILLAGE);
            let (i, j) = (0, 1);
            let room = sim.get(j).room;
            sim.edit(i).room = room;
            sim.edit(i).bonds.insert(j, Bond::default());
            sim.edit(j).bonds.insert(i, Bond::default());
            let day = 1440;
            let now = (9 * day..12 * day).find(|&t| {
                draw(sim.s.seed, i, t + 41) % 100 == 0
                    && draw(sim.s.seed, j, t + 2) % 6 == 5
                    && !crate::social::offers_help(sim.s.seed, i, t, false)
            }).unwrap();
            if over == Over::Unpaid {
                sim.owe_favour(j, i, "the washing", 0);
            } else {
                sim.edit(i).bonds.get_mut(&j).unwrap().sharp_at = Some(now - 120);
            }
            sim.s.clock.now = now - 15;
            sim.start(j, Personal, room, 90);
            sim.s.clock.now = now;
            sim.edit(j).mood = 100;
            sim.talk(i, j);
            let bond = &sim.get(i).bonds[&j];
            let line = bond.rift_line.as_ref().unwrap();
            let event = line.event;
            let words = line.words.clone();
            assert_eq!(line.over, over);
            let fight = sim.s.event(event).unwrap();
            assert_eq!(fight.said[0].text, words);
            assert_eq!(fight.said.iter().map(|l| l.who).collect::<Vec<_>>(), [i, j, i, j]);
            assert_eq!(sim.s.event(fight.parents[0]).unwrap().said, fight.said);

            // The initial speaker tries first. The other eventually comes back.
            sim.s.events.clear();
            for (attempt, (x, y, accepted)) in [(i, j, false), (i, j, false), (j, i, true)]
                .into_iter().enumerate()
            {
                let p = &sim.s.data.people[y];
                let threshold = 30 + p.community / 2 + p.duty / 4;
                let start = sim.s.clock.now + 12 * day;
                let at = (start..start + day).find(|&t| {
                    (((draw(sim.s.seed, y, t + 2) % 100) as i32) < threshold) == accepted
                }).unwrap();
                sim.s.clock.now = at - 15;
                sim.start(y, Personal, room, 90);
                sim.s.clock.now = at;
                sim.talk(x, y);
                let e = sim.s.events.iter().rev().find(|e| e.system == "social"
                    && matches!(e.kind.as_str(), "declined" | "accepted")).unwrap();
                assert_eq!(e.kind == "accepted", accepted);
                if attempt == 0 {
                    assert_eq!(e.said[1].who, j);
                    assert!(e.said[1].text.contains(&words));
                } else {
                    assert!(e.said.iter().all(|l| !l.text.contains(&words)));
                    assert_eq!(e.said.len(), if accepted { 4 } else { 2 });
                }
                let bond = &sim.get(i).bonds[&j];
                assert_eq!(bond.rift_line.is_none(), accepted);
                assert_eq!(bond.rift.is_none(), accepted);
            }
        }
    }

    /// Every conversation of the island's first `days`, oldest first.
    fn talks(seed: u64, days: u64) -> (Sim, Vec<Event>) {
        let mut sim = Sim::new(seed, ISLAND);
        let mut talks: Vec<Event> = vec![];
        for step in 1..=days * 48 {
            sim.advance(step * 30);
            let seen = talks.last().map_or(0, |e| e.id);
            talks.extend(
                sim.state()
                    .events
                    .iter()
                    .filter(|e| {
                        e.id > seen
                            && (e.system == "social"
                                && matches!(e.kind.as_str(), "accepted" | "declined")
                                || e.system == "romance" && !e.said.is_empty())
                    })
                    .cloned(),
            );
        }
        (sim, talks)
    }

    /// A reading aid: every conversation of twelve island days, as spoken.
    /// `cargo test --offline -q -p sim_core --lib transcript -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn transcript() {
        let (sim, talks) = talks(42, 12);
        let d = &sim.state().data;
        for e in talks {
            println!(
                "TALK d{} {:02}:{:02} {} [{}] {}",
                e.time / 1440,
                e.time % 1440 / 60,
                e.time % 60,
                d.rooms[e.room].name,
                e.kind,
                e.detail
            );
            for line in &e.said {
                println!("  SAID {}: {}", first(&d.people[line.who].name), line.text);
            }
        }
    }

    /// Every conversation on the island gets words, and the words are clean.
    #[test]
    fn every_conversation_is_spoken() {
        let (_, talks) = talks(42, 2);
        assert!(talks.len() > 500, "{}", talks.len());
        for e in &talks {
            // Two to four lines of talk, and up to four more when it ends in
            // a plan to meet or an apology for one missed (`meetup.rs`).
            assert!((2..=8).contains(&e.said.len()), "{e:?}");
            assert_ne!(e.said[0].who, e.said[1].who, "{e:?}");
            assert_eq!(e.said[0].who, e.actor);
            assert_eq!(Some(e.said[1].who), e.peer);
            for line in &e.said {
                let t = &line.text;
                assert!(!t.contains('{') && !t.contains("  ") && !t.contains(" ."), "{t}");
                assert!(!t.contains("ROLE") && !t.contains("FROM"), "{t}");
                assert!(t.ends_with(['.', '?', '!']), "{t}");
                assert!(t.chars().next().unwrap().is_uppercase(), "{t}");
            }
            // Nobody is answered with a grunt or a bare name, and a question
            // asked back gets its answer.
            for (at, line) in e.said.iter().enumerate() {
                assert!(line.text.contains(' '), "{e:?}");
                if line.text.ends_with(" You?") {
                    assert!(e.said.get(at + 1).is_some_and(|next| next.who != line.who), "{e:?}");
                }
            }
        }
    }
}
