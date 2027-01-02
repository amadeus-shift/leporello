//! Works out what is in one album from what was said in its network.

use crate::family::{Family, BIN};
use crate::keys::KeyId;
use crate::original::Header;
use crate::signed::{comment_words, picture_words, reaction_words, Signed};
use crate::{Agent, AlbumId, Hash, PersonId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picture {
    /// Which family key it is encrypted with.
    pub key: KeyId,
    pub header: Header,
    pub checksum: [u8; 32],
    /// Where the encrypted pieces are.
    pub pieces: Vec<Hash>,
    /// Small encrypted picture for the grid, with its header.
    pub preview: (Header, Hash),
    /// Seconds since 1970 as shown by a clock where it was taken.
    pub taken: i64,
    pub width: u32,
    pub height: u32,
    pub video_seconds: Option<u32>,
    pub mime: String,
    /// Set if it was moved here: who put it in originally and since when it is there.
    pub origin: Option<(PersonId, i64)>,
    /// By whoever put it in originally. Goes along when it is moved.
    #[serde(default)]
    pub signed: Option<Signed>,
}

impl Picture {
    /// Whether what it says about itself can be true. Nobody may make the others stumble.
    fn sound(&self) -> bool {
        let whole = |header: &Header, pieces: usize| header.pieces as usize == pieces && header.sound();
        whole(&self.header, self.pieces.len()) && whole(&self.preview.0, 1)
    }
}

/// Written in an album network. Unknown ones of later versions are skipped when reading.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fact {
    Picture(Box<Picture>),
    Delete { picture: Hash },
    /// The same picture now lies in another album.
    Moved { picture: Hash, to: AlbumId, checksum: [u8; 32] },
    /// `origin` is set if the comment moved along with its picture.
    Comment { picture: Hash, text: String, origin: Option<(PersonId, i64)>, answers: Option<Hash>, #[serde(default)] signed: Option<Signed> },
    Uncomment { comment: Hash },
    /// Only by whoever wrote it.
    Edit { comment: Hash, text: String, #[serde(default)] signed: Option<Signed> },
    /// To a picture or a comment; one for each person, empty takes it away.
    React { to: Hash, emoji: String, origin: Option<PersonId>, #[serde(default)] signed: Option<Signed> },
    /// For the album or one of its days. Empty takes it away.
    Text { day: Option<i32>, text: String },
    Cover { picture: Hash },
    /// The originals of these are completely on this device.
    Got { pictures: Vec<Hash> },
    /// Takes a deleted picture out of the bin, as long as it is there.
    Restore { picture: Hash },
}

impl Fact {
    /// What changes or takes away something, see [`crate::family::Cut`].
    fn weighs(&self) -> bool {
        !matches!(self, Self::Picture(_) | Self::Comment { .. } | Self::Got { .. })
    }

    /// Where the signature of the author goes, if it has none yet.
    pub fn unsigned(&mut self) -> Option<&mut Option<Signed>> {
        let signed = match self {
            Self::Picture(p) => &mut p.signed,
            Self::Comment { signed, .. } | Self::Edit { signed, .. } | Self::React { signed, .. } => signed,
            _ => return None,
        };
        signed.is_none().then_some(signed)
    }
}

#[derive(Clone, Debug)]
pub struct Item {
    pub hash: Hash,
    pub author: Agent,
    pub time: i64,
    pub fact: Fact,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub picture: Picture,
    pub by: PersonId,
    pub since: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    pub hash: Hash,
    pub picture: Hash,
    pub by: PersonId,
    pub time: i64,
    pub text: String,
    pub edited: bool,
    /// Came along with its picture from another album.
    pub moved: bool,
    /// The comment this one answers.
    pub answers: Option<Hash>,
    pub signed: Option<Signed>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reaction {
    pub emoji: String,
    pub signed: Option<Signed>,
}

/// Longer than any single emoji, far too short for a text.
const EMOJI: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    pub text: String,
    pub by: PersonId,
    pub time: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binned {
    pub shown: Shown,
    pub by: PersonId,
    pub time: i64,
}

/// See [`Contents::arrived`].
#[derive(Default)]
pub struct Arrived {
    files: BTreeSet<[u8; 32]>,
    bin: BTreeSet<([u8; 32], PersonId)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Contents {
    pub pictures: BTreeMap<Hash, Shown>,
    pub comments: Vec<Comment>,
    /// To pictures and comments.
    pub reactions: BTreeMap<Hash, BTreeMap<PersonId, Reaction>>,
    /// All versions, oldest first; the last one counts. `None` is the text of the album.
    pub texts: BTreeMap<Option<i32>, Vec<Text>>,
    pub cover: Option<Hash>,
    /// Deleted pictures, by whom and when. They can come back for [`BIN`].
    pub bin: BTreeMap<Hash, Binned>,
    /// Who has the original, or had it before taking the album off their phone.
    pub got: BTreeMap<Hash, BTreeSet<PersonId>>,
    /// Pictures that wait for their arrival in another album.
    pub moved: Vec<(Hash, AlbumId, [u8; 32])>,
    /// The files that went on to another album. Whatever was moved here before has arrived all the same.
    pub left: BTreeSet<[u8; 32]>,
    /// As in [`Family`], by key in this album.
    pub weighty: BTreeMap<Agent, Vec<Hash>>,
    pub unheard: Vec<(Agent, Hash)>,
}

impl Contents {
    /// What the author of this signs, if it can be known.
    pub fn words(&self, fact: &Fact) -> Option<Vec<u8>> {
        let checksum = |picture: &Hash| Some(&self.pictures.get(picture)?.picture.checksum);
        let comment = |hash: &Hash| self.comments.iter().find(|c| c.hash == *hash);
        match fact {
            Fact::Picture(p) => Some(picture_words(&p.header.id, &p.checksum)),
            Fact::Comment { picture, text, .. } => Some(comment_words(checksum(picture)?, text)),
            Fact::Edit { comment: to, text, .. } => Some(comment_words(checksum(&comment(to)?.picture)?, text)),
            Fact::React { to, emoji, .. } => match comment(to) {
                Some(c) => Some(reaction_words(checksum(&c.picture)?, Some(&c.text), emoji)),
                None => Some(reaction_words(checksum(to)?, None, emoji)),
            },
            _ => None,
        }
    }

    /// Who moves something may say whose it is only with that person's signature.
    fn vouched(&self, family: &Family, fact: &Fact) -> bool {
        let (origin, signed) = match fact {
            Fact::Picture(p) => (p.origin.map(|(by, _)| by), &p.signed),
            Fact::Comment { origin, signed, .. } => (origin.map(|(by, _)| by), signed),
            Fact::React { origin, signed, .. } => (*origin, signed),
            _ => return false,
        };
        let (Some(by), Some(signed)) = (origin, signed) else { return false };
        family.owner(&signed.seat) == Some(by) && self.words(fact).is_some_and(|words| signed.good(&words))
    }

    pub fn replay(family: &Family, mut items: Vec<Item>) -> Self {
        items.sort_by_key(|i| (i.time, i.hash));
        let mut all = Self::default();
        let mut deleted: Vec<(Hash, PersonId, i64, bool)> = Vec::new();
        let mut uncommented: Vec<(Hash, PersonId)> = Vec::new();
        let mut edits: Vec<(Hash, PersonId, String, Option<Signed>)> = Vec::new();
        for item in items {
            let Some(me) = family.speaker(&item.author, item.time) else { continue };
            if item.fact.weighs() {
                if !family.heard_in_album(&item.author, &item.hash) {
                    all.unheard.push((item.author, item.hash));
                    continue;
                }
                all.weighty.entry(item.author).or_default().push(item.hash);
            }
            let vouched = all.vouched(family, &item.fact);
            match item.fact {
                Fact::Picture(picture) if !picture.sound() => {}
                Fact::Picture(picture) => {
                    let (by, since) = picture.origin.filter(|_| vouched).unwrap_or((me, item.time));
                    all.got.entry(item.hash).or_default().insert(me);
                    all.pictures.insert(item.hash, Shown { picture: *picture, by, since });
                }
                Fact::Delete { picture } => deleted.push((picture, me, item.time, true)),
                Fact::Restore { picture } => deleted.push((picture, me, item.time, false)),
                Fact::Moved { picture, to, checksum } => all.moved.push((picture, to, checksum)),
                Fact::Comment { picture, text, origin, answers, signed } => {
                    let (by, time) = origin.filter(|_| vouched).unwrap_or((me, item.time));
                    all.comments.push(Comment { hash: item.hash, picture, by, time, text, edited: false, moved: origin.is_some(), answers, signed });
                }
                Fact::Uncomment { comment } => uncommented.push((comment, me)),
                Fact::Edit { comment, text, signed } => edits.push((comment, me, text, signed)),
                Fact::React { origin: Some(_), .. } if !vouched => {}
                Fact::React { to, emoji, origin, signed } => {
                    let all = all.reactions.entry(to).or_default();
                    let by = origin.unwrap_or(me);
                    if emoji.is_empty() {
                        all.remove(&by);
                    } else if emoji.len() <= EMOJI {
                        all.insert(by, Reaction { emoji, signed });
                    }
                }
                Fact::Text { day, text } => {
                    all.texts.entry(day).or_default().push(Text { text, by: me, time: item.time });
                }
                Fact::Cover { picture } => all.cover = Some(picture),
                Fact::Got { pictures } => pictures.into_iter().for_each(|p| {
                    all.got.entry(p).or_default().insert(me);
                }),
            }
        }
        // Judged at the end, since a picture may arrive later than its deletion by a wrong clock.
        for (picture, by, time, gone) in deleted {
            let may = |p: &Shown| p.by == by || family.admin(&by);
            if gone && all.pictures.get(&picture).is_some_and(may) {
                let shown = all.pictures.remove(&picture).expect("just seen");
                all.bin.insert(picture, Binned { shown, by, time });
            } else if !gone && all.bin.get(&picture).is_some_and(|b| may(&b.shown) && time < b.time + BIN) {
                let binned = all.bin.remove(&picture).expect("just seen");
                all.pictures.insert(picture, binned.shown);
            }
        }
        all.comments.retain(|c| !uncommented.iter().any(|(hash, me)| *hash == c.hash && (c.by == *me || family.admin(me))));
        for (comment, me, text, signed) in edits {
            if let Some(c) = all.comments.iter_mut().find(|c| c.hash == comment && c.by == me) {
                (c.text, c.edited, c.signed) = (text, true, signed);
            }
        }
        all.once();
        all.comments.retain(|c| all.pictures.contains_key(&c.picture));
        let comments: BTreeSet<Hash> = all.comments.iter().map(|c| c.hash).collect();
        all.comments.iter_mut().for_each(|c| c.answers = c.answers.filter(|a| comments.contains(a)));
        all.reactions.retain(|to, who| !who.is_empty() && (all.pictures.contains_key(to) || comments.contains(to)));
        all.got.retain(|p, _| all.pictures.contains_key(p));
        all.comments.sort_by_key(|c| (c.time, c.hash));
        all.cover = all.cover.filter(|c| all.pictures.contains_key(c));
        all
    }

    /// The same file put in twice is shown once, the first one. Its comments come together.
    fn once(&mut self) {
        let moved: BTreeSet<Hash> = self.moved.iter().map(|(hash, ..)| *hash).collect();
        // One that came back counts, not the one that had gone, or both would be hidden.
        let mut order: Vec<(bool, i64, Hash, [u8; 32])> = self.pictures.iter().map(|(h, s)| (s.picture.origin.is_none() || moved.contains(h), s.since, *h, s.picture.checksum)).collect();
        order.sort_unstable();
        let mut first: BTreeMap<[u8; 32], Hash> = BTreeMap::new();
        for (_, _, hash, checksum) in order {
            let kept = *first.entry(checksum).or_insert(hash);
            if kept != hash {
                self.pictures.remove(&hash);
                let got = self.got.remove(&hash).unwrap_or_default();
                self.got.entry(kept).or_default().extend(got);
                // What was said about it came back along with the other one.
                if moved.contains(&hash) && !moved.contains(&kept) {
                    continue;
                }
                for (who, emoji) in self.reactions.remove(&hash).unwrap_or_default() {
                    self.reactions.entry(kept).or_default().entry(who).or_insert(emoji);
                }
                self.comments.iter_mut().filter(|c| c.picture == hash).for_each(|c| c.picture = kept);
                if self.cover == Some(hash) {
                    self.cover = Some(kept);
                }
            }
        }
    }

    /// True if the file is here to stay, and not only until it has arrived elsewhere.
    pub fn holds(&self, checksum: &[u8; 32]) -> bool {
        self.pictures.iter().any(|(hash, p)| p.picture.checksum == *checksum && !self.moved.iter().any(|(moved, ..)| moved == hash))
    }

    /// Every file that is or was here. In the bin it only stands for that of the same person,
    /// so that nobody makes a picture of somebody else disappear by deleting a copy of it.
    pub fn arrived(&self) -> Arrived {
        Arrived {
            files: self.pictures.values().map(|p| p.picture.checksum).chain(self.left.iter().copied()).collect(),
            bin: self.bin.values().map(|b| (b.shown.picture.checksum, b.shown.by)).collect(),
        }
    }

    /// Hides pictures that have really arrived in the album they were moved to.
    pub fn let_go(&mut self, arrived: &BTreeMap<AlbumId, Arrived>) {
        for (picture, to, checksum) in std::mem::take(&mut self.moved) {
            let Some(by) = self.pictures.get(&picture).filter(|p| p.picture.checksum == checksum).map(|p| p.by) else { continue };
            if arrived.get(&to).is_some_and(|a| a.files.contains(&checksum) || a.bin.contains(&(checksum, by))) {
                self.pictures.remove(&picture);
                self.left.insert(checksum);
            } else {
                self.moved.push((picture, to, checksum));
            }
        }
    }
}
