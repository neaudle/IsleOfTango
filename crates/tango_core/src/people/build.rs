// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What somebody is made of: their size, their face, and the clothes they
//! stand up in.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Kind {
    /// Long snout, swept horns, heavy tapering tail.
    Dragon,
    /// Pointed ears and a brush of a tail.
    Canine,
    /// Broad, round-eared, next to no tail.
    Bear,
    /// Slight and very long in the ear.
    Hare,
    /// Scales, fins for ears and a great sweeping tail with a fan on the end.
    Fish,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Extra {
    None,
    Cap(u32),
    Beanie(u32),
    Apron(u32),
    Scarf(u32),
}

/// How somebody's clothes are cut.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Cut {
    /// Knitted, with the sleeves pushed up.
    Jumper,
    /// The same, two sizes too big, over shorts.
    Baggy,
    /// Buttoned, down to the knee.
    Coat,
    /// Loose, long and seamed in coloured yarn.
    Smock,
    /// A bib and braces over a jersey.
    Overalls,
    /// Fleece, with no sleeves.
    Vest,
}

/// How somebody's face is marked, over a pale jaw and throat.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Marking {
    Plain,
    /// Darker round the eyes and down the bridge of the nose.
    Mask,
    /// Bars across the brow and the backs of the cheeks.
    Stripes,
    /// One broad streak from the crown to the nose.
    Blaze,
    /// Freckles over the bridge and the brow.
    Spots,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Hair {
    /// None to speak of: fur, and a tuft or two.
    Bare,
    /// Long and swept over one eye.
    Sweep,
    /// Short, choppy and never combed.
    Shag,
    /// Parted, with a lock down each side of the face and more behind.
    Long,
    /// Standing up in a ridge and running down the back of the neck.
    Crest,
}

/// What makes a face theirs.
#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Features {
    pub iris: u32,
    pub marking: Marking,
    /// The colour of the marking.
    pub mark: u32,
    pub hair: Hair,
    /// How the corners of the mouth sit when nothing is happening:
    /// -1 turned right down .. 1 a grin.
    pub rest: f32,
    /// One brow higher than the other, 0 level .. 1 openly unconvinced.
    pub wry: f32,
    /// A tooth that shows with the mouth shut.
    pub fang: bool,
}

/// Somebody's body and clothes. The game uses the size; the window draws
/// the rest, so both agree on who is standing there.
#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Build {
    pub kind: Kind,
    /// Metres to the top of the head.
    pub height: f32,
    /// 1 is average for an islander; they are big people.
    pub bulk: f32,
    /// Tail length as a share of height.
    pub tail: f32,
    /// How heavy-lidded they look, 0 wide awake .. 1 half asleep.
    pub lids: f32,
    pub fur: u32,
    pub pale: u32,
    pub paws: u32,
    pub hair: u32,
    pub top: u32,
    pub legs: u32,
    pub cut: Cut,
    /// The colour their seams, edges and buttons are picked out in.
    pub trim: u32,
    pub extra: Extra,
    pub face: Features,
}

impl Build {
    pub fn with_face(self, face: Features) -> Build {
        Build { face, ..self }
    }

    pub fn wearing(self, cut: Cut, trim: u32) -> Build {
        Build { cut, trim, ..self }
    }
}
