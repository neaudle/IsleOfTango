//! The delivery bot in the air. How far it flew and how it came down are
//! the driver's doing and are measured where it happened; the island keeps
//! only what people make of it: what whoever was watching said, what they
//! remember, and the longest jump anybody has seen, with where it landed.
use super::*;
use crate::RoverWord;

/// A jump somebody watched.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Jump {
    /// Wheels off to wheels down, in tenths of a metre.
    pub decimetres: u32,
    /// Where it came down (world east, south).
    pub landed: [f64; 2],
    pub seen_by: Id,
    pub at: Minute,
    /// Off the old loading ramp, rather than a bank or a hillside.
    pub ramp: bool,
}

/// How it came down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landing {
    /// On its wheels with everything still aboard.
    Clean,
    /// On its wheels, and the load went on without it.
    Shed,
    /// Hard enough to dent it.
    Hard,
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn metres(decimetres: u32) -> String {
    format!("{}.{} m", decimetres / 10, decimetres % 10)
}

impl Sim {
    /// The bot left the ground and came down again `decimetres` further on.
    /// A jump nobody saw changes nothing. Returns whether it is the longest
    /// anyone has seen.
    pub fn rover_jump(&mut self, decimetres: u32, landed: [f64; 2], ramp: bool, how: Landing, seen_by: Option<Id>) -> bool {
        let who = seen_by.filter(|&w| {
            self.active_resident(w).is_some_and(|p| p.machine.is_none() && p.born_at.is_none())
                && !matches!(self.get(w).act, Sleep)
        });
        let Some(who) = who else { return false };
        let now = self.s.clock.now;
        let best = self.s.rover_jump.as_ref().map_or(0, |j| j.decimetres);
        let record = how != Landing::Hard && decimetres > best && decimetres >= 20;
        let serial = self.s.rover_word.serial + 1;
        let roll = (draw(self.s.seed, who * 79 + 23, now + serial) % 3) as usize;
        let d = metres(decimetres);
        let text = match how {
            Landing::Hard => [
                "Oof. I felt that from here. Is it still in one piece?".to_string(),
                "That is not what the ramp is for. Well. It might be. Not like that.".to_string(),
                format!("{d} and a dent. Take it to the depot before something drops off."),
            ][roll]
                .clone(),
            _ if record && best == 0 && ramp => [
                format!("It went off the ramp. Somebody finally went off the ramp! {d}!"),
                format!("Thirty years everyone has looked at that ramp, and it’s the cooler that does it. {d}."),
                format!("Ha! Off the end and still on its wheels. {d}. I’m putting a stake in."),
            ][roll]
                .clone(),
            _ if record => [
                format!("{d}! That’s past the stake. I’m moving the stake."),
                format!("Further than last time! {d}. Nobody is going to believe me."),
                format!("{d}. That’s the longest I’ve seen anything go that wasn’t thrown."),
            ][roll]
                .clone(),
            Landing::Shed => [
                "The bot landed. The cargo is still deciding.".to_string(),
                format!("{d}, and whatever you were carrying did about half that again."),
                "Lovely jump. You’ve left something behind, mind.".to_string(),
            ][roll]
                .clone(),
            Landing::Clean if decimetres >= 40 => [
                format!("{d}. Not bad. Not the furthest, but not bad."),
                "Again! Go on, do it again!".to_string(),
                format!("All four wheels down. {d}, I make it."),
            ][roll]
                .clone(),
            Landing::Clean => [
                "A hop. I’ve seen sheep clear more.".to_string(),
                "Was that on purpose?".to_string(),
                "Faster next time, little one.".to_string(),
            ][roll]
                .clone(),
        };
        self.s.rover_word = RoverWord { serial, who, text, took: false };
        if !record {
            return false;
        }
        let name = self.name(who);
        let from = if ramp { "off the old loading ramp" } else { "clear of the ground" };
        let detail = if best == 0 {
            format!("The delivery bot jumped {d} {from} and landed on its wheels. {} saw it and marked the place.", first(&name))
        } else {
            format!(
                "The delivery bot jumped {d} {from}, further than the {} anyone had seen before. {} moved the stake.",
                metres(best),
                first(&name)
            )
        };
        let event = self.log(who, "street", "saw the bot jump", None, detail, Payload::Bot, vec![]);
        self.remember(who, event, format!("I watched the delivery bot fly {d} {from} and land it."));
        self.s.rover_jump = Some(Jump { decimetres, landed, seen_by: who, at: now, ramp });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_longest_jump_somebody_saw_is_kept() {
        let mut sim = Sim::new(42, EVERYONE);
        let who = sim.active_residents().map(|p| p.id).find(|&i| sim.get(i).act != Sleep).unwrap();
        // Unseen, it is nobody's story.
        assert!(!sim.rover_jump(70, [1., 2.], true, Landing::Clean, None));
        assert!(sim.s.rover_jump.is_none());
        assert!(sim.rover_jump(70, [1., 2.], true, Landing::Clean, Some(who)));
        assert!(sim.s.rover_word.text.contains("7.0 m"), "{}", sim.s.rover_word.text);
        // Shorter, or longer and wrecked, does not move the stake.
        assert!(!sim.rover_jump(50, [3., 4.], true, Landing::Clean, Some(who)));
        assert!(!sim.rover_jump(120, [3., 4.], true, Landing::Hard, Some(who)));
        assert!(sim.rover_jump(81, [5., 6.], false, Landing::Shed, Some(who)));
        let best = sim.s.rover_jump.clone().unwrap();
        assert_eq!((best.decimetres, best.landed, best.seen_by), (81, [5., 6.], who));
        // The standing record is told in the Chronicle under the bots.
        let mut stories = crate::stories::Stories::default();
        for e in sim.s.events.iter() {
            stories.observe(e);
        }
        let heads: Vec<_> = stories.told(&sim, None, 10).into_iter().map(|t| (t.category, t.headline)).collect();
        assert!(heads.iter().any(|(c, h)| *c == "The bots" && h.contains("flew 8.1 m")), "{heads:?}");
    }
}
