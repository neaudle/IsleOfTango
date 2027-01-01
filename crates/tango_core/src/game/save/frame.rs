// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Wire format for an island alone or preceded by a camera record.
//! Inspect borrowed bytes before deciding whether to open or rotate a save.
use Failure::{Lost, Unknown};

/// Every island begins with this. The number after it was a version once, and means nothing now.
const FIRST: &[u8] = b"Tango island";
const INCOMPLETE: Failure = Lost("incomplete island save");
const DAMAGED: Failure = Lost("damaged island save");
const HEADER: &str = "Tango island 37\n";

pub(super) fn encode(mut data: String, write: impl FnOnce(&mut String) -> ron::Result<()>) -> Result<String, String> {
    data.push_str(HEADER);
    let check = data.len();
    data.push_str("00000000\n");
    let start = data.len();
    write(&mut data).map_err(|e| e.to_string())?;
    let crc = crc32fast::hash(&data.as_bytes()[start..]);
    data.replace_range(check..start - 1, &format!("{crc:08x}"));
    Ok(data)
}

/// A borrowed simulation payload. Only the framing checks below can produce
/// one, so browsing, resuming and backup rotation can share the same verdict.
pub struct CheckedIsland<'a>(pub(super) &'a [u8]);

impl<'a> CheckedIsland<'a> {
    pub(super) fn check(data: &'a [u8]) -> Result<Self, Failure> {
        if !data.starts_with(FIRST) {
            return Err(if FIRST.starts_with(data) { INCOMPLETE } else { Unknown("not an island save") });
        }
        let (label, rest) = line(data).ok_or(INCOMPLETE)?;
        let (check, body) = line(rest).ok_or(INCOMPLETE)?;
        std::str::from_utf8(label).map_err(|_| DAMAGED)?;
        Self::verify(check, body)
    }

    fn verify(check: &[u8], body: &'a [u8]) -> Result<Self, Failure> {
        if check != format!("{:08x}", crc32fast::hash(body)).as_bytes() {
            return Err(DAMAGED);
        }
        Ok(Self(body))
    }

    /// After a failed check, tolerate one overwritten framing byte of a
    /// current save. Both checksum and payload must still match verbatim.
    fn recover_frame(data: &'a [u8]) -> Option<Self> {
        let end = HEADER.len() + 8;
        let separator = *data.get(end)?;
        let differences = data.iter().zip(HEADER.as_bytes()).filter(|(a, b)| a != b).count();
        if differences + usize::from(separator != b'\n') != 1 {
            return None;
        }
        Self::verify(&data[HEADER.len()..end], &data[end + 1..]).ok()
    }
}

fn line(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let end = bytes.iter().position(|&b| b == b'\n')?;
    Some((&bytes[..end], &bytes[end + 1..]))
}

const VIEW: &str = "View 1 ";

pub(super) fn view_header(view: &impl serde::Serialize) -> Result<String, String> {
    let view = ron::to_string(view).map_err(|e| e.to_string())?;
    Ok(format!("{VIEW}{:08x} {view}\n", crc32fast::hash(view.as_bytes())))
}

fn checked_payload(payload: &[u8]) -> Option<&str> {
    let (check, view) = std::str::from_utf8(payload).ok()?.split_once(' ')?;
    (check == format!("{:08x}", crc32fast::hash(view.as_bytes()))).then_some(view)
}

pub struct Records<'a> {
    pub file: &'a [u8],
    pub view: &'a str,
    pub island: CheckedIsland<'a>,
    /// Recovered saves can be played but must never displace the backup.
    pub repaired: bool,
}

// Only definite damage to a known format warrants a rollback.
pub enum Failure {
    Lost(&'static str),
    Unknown(&'static str),
}

impl Failure {
    pub fn message(self) -> &'static str {
        match self {
            Self::Lost(why) | Self::Unknown(why) => why,
        }
    }
}

pub fn records(file: &[u8]) -> Result<Records<'_>, Failure> {
    // A newline can even land inside the label. Require an intact v1
    // payload and island before treating a near match as a lost view.
    if let Some((label, rest)) = file.split_at_checked(VIEW.len())
        && label != VIEW.as_bytes()
        && label.iter().zip(VIEW.as_bytes()).filter(|(a, b)| a != b).count() == 1
        && label[5] == b'1'
        && let Some((payload, data)) = line(rest)
        && checked_payload(payload).is_some()
        && let Ok(island) = CheckedIsland::check(data)
    {
        return Ok(Records { file, view: "drive", island, repaired: true });
    }
    let Some((header, data)) = line(file) else {
        return Err(if VIEW.as_bytes().starts_with(file) || file.starts_with(VIEW.as_bytes()) {
            Lost("missing session header")
        } else {
            Unknown("missing session header")
        });
    };
    let Some(payload) = header.strip_prefix(VIEW.as_bytes()) else {
        // The earliest sessions were a single word, without a checksum.
        let view = match header {
            b"drive" => "drive",
            b"mount" => "mount",
            b"cinema" => "cinema",
            _ => return Err(Unknown("unrecognized session")),
        };
        let island = CheckedIsland::check(data).map_err(|e| Unknown(e.message()))?;
        return Ok(Records { file, view, island, repaired: false });
    };
    let view = checked_payload(payload);
    let error = match CheckedIsland::check(data) {
        Ok(island) => return Ok(Records { file, view: view.unwrap_or("drive"), island, repaired: view.is_none() }),
        Err(error) => error,
    };
    if let Some(view) = view {
        let island = CheckedIsland::recover_frame(data).ok_or(error)?;
        return Ok(Records { file, view, island, repaired: true });
    }

    // A stray or missing newline in the view can put the first
    // line break on either side of the true boundary.
    let start = &HEADER.as_bytes()[..FIRST.len() + 1];
    if !data.starts_with(start)
        && let Some(at) = file.windows(start.len()).position(|part| part == start)
        && let Ok(island) = CheckedIsland::check(&file[at..])
    {
        return Ok(Records { file, view: "drive", island, repaired: true });
    }
    Err(error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writing_a_session_keeps_the_island_readable_on_its_own() {
        let header = view_header(&123u32).unwrap();
        let file = encode(header, |out| { out.push_str("abc"); Ok(()) }).unwrap();
        assert_eq!(file, "View 1 884863d2 123\nTango island 37\n352441c2\nabc");
        let mut bytes = file.into_bytes();
        bytes.pop();
        assert!(matches!(records(&bytes), Err(Lost(_))));
    }

    #[test]
    fn only_known_views_can_be_reset() {
        let view = "(mode:Mount,clock:321.0)";
        let island = "Tango island 36\n00000000\n";
        let file = format!("View 1 {:08x} {view}\n{island}", crc32fast::hash(view.as_bytes()));
        assert!(!records(file.as_bytes()).ok().unwrap().repaired, "older island number");
        assert_eq!(records(file.as_bytes()).ok().unwrap().view, view);
        let broken = file.replace("321", "123");
        assert_eq!(records(broken.as_bytes()).ok().unwrap().view, "drive");
        assert_eq!(records(format!("cinema\n{island}").as_bytes()).ok().unwrap().view, "cinema");
        for version in ["2", "10", "X"] {
            let other = file.replace("View 1", &format!("View {version}"));
            assert!(matches!(records(other.as_bytes()), Err(Failure::Unknown(_))));
        }
    }

    #[test]
    fn distinguish_interrupted_writes_from_recoverable_headers() {
        let view = "(mode:Mount,clock:321.0)";
        let header = format!("View 1 {:08x} {view}", crc32fast::hash(view.as_bytes()));
        let body = "island •";
        let file = format!("{header}\nTango island 37\n{:08x}\n{body}", crc32fast::hash(body.as_bytes()));
        let bytes = file.as_bytes();
        for cut in 0..bytes.len() {
            assert!(matches!(records(&bytes[..cut]), Err(Failure::Lost(_))), "cut at {cut}");
        }
        let foreign = format!("{header}\nSomething else\n");
        assert!(matches!(records(foreign.as_bytes()), Err(Failure::Unknown(_))));
        assert!(matches!(records(b"View 2 future"), Err(Failure::Unknown(_))));

        let separator = bytes.len() - body.len() - 1;
        for i in (0..separator - 8).chain([separator]) {
            if i == 5 { continue; } // An unknown camera version must stay unknown.
            for bad in [0xff, b'\n'] {
                if bytes[i] == bad { continue; }
                let mut broken = bytes.to_vec();
                broken[i] = bad;
                let record = records(&broken).unwrap_or_else(|_| panic!("byte {i} replaced by {bad}"));
                assert!(record.repaired);
                assert_eq!(record.view, if i <= header.len() { "drive" } else { view });
            }
        }
        for i in separator - 8..separator {
            let mut broken = bytes.to_vec();
            broken[i] = 0xff;
            assert!(matches!(records(&broken), Err(Failure::Lost(_))));
        }
    }
}
