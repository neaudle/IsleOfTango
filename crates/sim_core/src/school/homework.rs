//! What went home on a slate and what came back to the classroom.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Homework {
    pub duty: Id,
    pub helper: Id,
    pub event: u64,
    pub day: u64,
}

struct Lesson {
    home: [&'static str; 3],
    class: [&'static str; 2],
    shown: &'static str,
    learned: &'static str,
}

fn lesson(key: &str, second: bool) -> Option<Lesson> {
    Some(match key {
        "reach-school-chart" if second => Lesson {
            home: ["I forgot where to put {place}.", "Here, give me your finger. Walk me to work.", "Wait. I've got the coast backwards."],
            class: ["I had to draw the way to {place} for {who}.", "Can you take us there too?"],
            shown: "worked out the way to {place} on a chart with {who}",
            learned: "retraced the way to {place} that {who} helped map at home",
        },
        "reach-school-knots" if second => Lesson {
            home: ["Close your eyes. Can you still tie it?", "I can tie a fine big mess. Your turn.", "You peeked!"],
            class: ["I tried this with {who}. Can I do it with my eyes shut?", "I'll hold the other end."],
            shown: "challenged {who} to tie a bowline with eyes shut",
            learned: "asked to try the knot with eyes shut after a challenge at home with {who}",
        },
        "reach-school-chart" => Lesson {
            home: ["I got the capes backwards.", "Start at our door. Which one do you walk to first?", "Oh! Give me the pencil."],
            class: ["I start at our front door now. That's how {who} showed me.", "There. Both capes in order."],
            shown: "traced the walk from home with {who} to sort out the two capes",
            learned: "got the capes in order by remembering the route {who} traced at home",
        },
        "reach-school-knots" => Lesson {
            home: ["Pull as hard as you can.", "It holds. Now how do we get our table back?", "Here. Bend this bit and it comes loose."],
            class: ["I had to untie it for {who} at home.", "Show us the bit you bend."],
            shown: "taught {who} how to free a table leg from a bowline",
            learned: "showed the class how to undo a tight bowline, just as they had shown {who}",
        },
        "reach-school-history" => Lesson {
            home: ["How many ships brought the first people here?", "How many did you draw?", "Six. I might have to rub a few out."],
            class: ["I drew six ships. {who} asked me where I got six.", "Good question. What can we actually find out?"],
            shown: "had second thoughts about the six ships in a drawing of the first landing after talking to {who}",
            learned: "asked how many ships really made the first landing, a question that began with {who}",
        },
        "reach-school-sums" => Lesson {
            home: ["Nine right. Three wrong.", "Turn the slate over. Set me the three.", "You're doing them the long way too!"],
            class: ["Even {who} had to do these the long way.", "Then let's see if we can save you both some work."],
            shown: "gave {who} the three hardest sums on the slate",
            learned: "asked for a quicker way through the sums that had taken both them and {who} so long",
        },
        "reach-school-reading" => Lesson {
            home: ["Want the whole page again?", "Only if you do the voices.", "You have to do the gull."],
            class: ["At home {who} gets to be the gull.", "All right. I'll be the gull today."],
            shown: "read a page aloud and gave {who} the part of the gull",
            learned: "read aloud with the teacher taking the part {who} had at home",
        },
        _ => return None,
    })
}

impl Sim {
    pub(super) fn show_lesson(&mut self, i: Id, grown: Id, duty: Id) {
        let day = self.s.clock.now / 1440;
        let second = draw(self.s.seed, i, day + 405) % 2 == 0;
        let Some(lines) = lesson(&self.s.data.duties[duty].key, second) else { return };
        let helper = &self.s.data.people[grown];
        let place = self.s.data.rooms[helper.job].spoken();
        let full = &self.s.data.people[i].name;
        let detail = lines.shown.replace("{who}", &helper.name).replace("{place}", &place);
        let event = self.log(i, SYSTEM, SHOWN, Some(grown), format!("{full} {detail}."), Payload::School, vec![]);
        self.s.event_mut(event).unwrap().said = [i, grown, i]
            .into_iter()
            .zip(lines.home)
            .map(|(who, text)| Line { who, text: text.replace("{place}", &place) })
            .collect();
        self.s.school.pupils.get_mut(&i).unwrap().homework = Some(Homework {
            duty,
            helper: grown,
            event,
            day,
        });
        self.edit(i).mood += 6;
        self.edit(grown).mood += 6;
        self.warm(i, grown, 1);
    }

    /// Only in a matching lesson with a teacher present. The original
    /// event ID still leads back home after a weekend or a save and reload.
    pub(super) fn recall_lesson(&mut self, i: Id, teacher: Id, work: Homework) {
        let second = draw(self.s.seed, i, work.day + 405) % 2 == 0;
        let Some(lines) = lesson(&self.s.data.duties[work.duty].key, second) else { return };
        let Some(helper) = self.s.data.people.get(work.helper) else { return };
        let place = self.s.data.rooms[helper.job].spoken();
        let detail = lines.learned.replace("{who}", &helper.name).replace("{place}", &place);
        let name = self.given(work.helper);
        let full = &self.s.data.people[i].name;
        let event = self.log(i, SYSTEM, HAND_UP, Some(teacher), format!("{full} {detail}."), Payload::School, vec![work.event]);
        self.s.event_mut(event).unwrap().said = [i, teacher]
            .into_iter()
            .zip(lines.class)
            .map(|(who, text)| Line {
                who,
                text: text.replace("{who}", &name).replace("{place}", &place),
            })
            .collect();
        self.s.school.pupils.get_mut(&i).unwrap().homework = None;
        self.warm(i, teacher, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lesson_can_come_back_after_a_save() {
        let mut sim = Sim::new(42, EVERYONE);
        let i = sim.pupils()[0];
        let grown = sim.s.data.people[i].family.caregivers[0];
        let school = sim.s.data.people[i].job;
        let teacher = sim.s.data.people.iter()
            .find(|p| p.job == school && !p.is_child()).unwrap().id;
        let duty = sim.s.data.duties.iter()
            .position(|d| d.key == "reach-school-reading").unwrap();
        sim.s.school.pupils.entry(i).or_default().lesson = Some(duty);
        sim.show_lesson(i, grown, duty);
        let home = sim.s.events.back().unwrap();
        assert_eq!(home.peer, Some(grown));
        assert_eq!(home.said[1].who, grown);
        let origin = home.id;
        let (state, agents) = sim.snapshot();
        let mut sim = Sim::restore(state, agents).unwrap();
        let work = sim.s.school.pupils[&i].homework.unwrap();
        sim.recall_lesson(i, teacher, work);
        let class = sim.s.events.back().unwrap();
        assert!(class.parents.contains(&origin));
        assert_eq!(class.said[1].who, teacher);
        assert!(class.said[0].text.contains(&sim.given(grown)));
        assert!(sim.s.school.pupils[&i].homework.is_none());
    }
}
