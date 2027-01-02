//! Works out who belongs to the family, who may do what and which albums there are.
//!
//! Every device gets the same facts sooner or later, in any order, and comes to the same result
//! because it replays them by time. A fact its author was not entitled to simply does not count.

use crate::keys::{DevicePublic, InviteSecret, KeyId, KeyRing};
use crate::original::Error;
use crate::signed::{good, seat_words};
use crate::{Agent, AlbumId, Hash, PersonId};
use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;
use std::collections::{BTreeMap, BTreeSet};

pub const DAY: i64 = 86_400_000_000;
/// Two who remove each other within this time did not know of the other's removal. Only for
/// removals that do not say what was known.
const AT_ONCE: i64 = 600_000_000;
const ABSENT: i64 = 21 * DAY;
const NOTICE: i64 = 7 * DAY;
pub const BIN: i64 = 30 * DAY;
/// The code for a further device of one's own brings no new name to look at, so it is good for a short time only.
pub const OWN_CODE: i64 = 10 * 60_000_000;

/// Written in the family network. Unknown ones of later versions are skipped when reading.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fact {
    /// The first fact of a family, by its founder.
    Founded { family: String, name: String, keys: DevicePublic },
    Name { name: String },
    /// A quiet one was made by the app itself, for a device that was confirmed in another family.
    Invite {
        id: [u8; 16],
        own: bool,
        #[serde(default)]
        quiet: bool,
    },
    Decline { request: Hash },
    /// With the new family key for everyone who stays. One's own person means leaving.
    ///
    /// `knew` is what the remover knew of them, see [`Cut`].
    Remove {
        person: PersonId,
        keys: Rekey,
        #[serde(default)]
        knew: Option<ByteBuf>,
    },
    RemoveDevice {
        device: Agent,
        keys: Rekey,
        #[serde(default)]
        knew: Option<ByteBuf>,
    },
    /// Hands on keys that a device should have but did not get.
    Rekey(Rekey),
    Admin { person: PersonId, on: bool },
    /// The founder's role goes to another admin.
    Head { person: PersonId },
    Takeover,
    TakeoverStop,
    /// The family itself gets another name.
    Rename { family: String },
    /// The head ends the family for everybody, or thinks better of it.
    Dissolve { on: bool },
    /// The app was opened by hand. At most once a day.
    Opened,
    Album { id: AlbumId, network: [u8; 32], title: String, year: Option<i32> },
    Title { album: AlbumId, title: String },
    DeleteAlbum { album: AlbumId },
    RestoreAlbum { album: AlbumId },
    /// The key this device signs with in an album network, and that key's signature to it.
    Seat {
        album: AlbumId,
        agent: Agent,
        #[serde(default)]
        proof: ByteBuf,
    },
    /// This device has so many pictures of the album completely.
    Has { album: AlbumId, pictures: u32 },
    /// "I would like to take the album off this phone, does somebody keep it?"
    MayDrop { album: AlbumId },
    /// "I keep it", only to be given while the device has it completely.
    Keep { album: AlbumId, to: Agent },
    /// Somebody who stays replaces the key that somebody who went has made.
    NewKey(Rekey),
    /// A small picture of the person, or nothing to take it away.
    Face {
        #[serde(with = "serde_bytes")]
        picture: Vec<u8>,
    },
    /// "This device had said that, too, before it was removed."
    Knew { device: Agent, items: ByteBuf },
    /// What the devices of one person tell each other, see [`crate::own`].
    Own { to: Vec<(Agent, ByteBuf)> },
    /// Whoever made the album, or an admin, wants it no longer. Unlike [`Fact::DeleteAlbum`] of
    /// earlier versions it takes no pictures away.
    GiveUp { album: AlbumId },
}

impl Fact {
    /// What changes or takes away something of others. After a removal it only counts if it was
    /// known before; anything else could be dated back.
    fn weighs(&self) -> bool {
        !matches!(
            self,
            Self::Founded { .. } | Self::Invite { .. } | Self::Opened | Self::Album { .. } | Self::Seat { .. } | Self::Has { .. } | Self::MayDrop { .. } | Self::Keep { .. } | Self::Own { .. }
        )
    }
}

/// Enough of a hash to recognise it.
type Short = [u8; 16];

fn short(hash: &Hash) -> Short {
    *hash.first_chunk().expect("32 bytes")
}

/// As many as fit well into one fact.
const KNOWN: usize = 50_000;

pub fn known<'a>(hashes: impl IntoIterator<Item = &'a Hash>) -> ByteBuf {
    ByteBuf::from(hashes.into_iter().take(KNOWN).flat_map(short).collect::<Vec<u8>>())
}

fn knows(known: &[u8], hash: &Hash) -> bool {
    known.chunks_exact(16).any(|k| k == short(hash))
}

/// The end of some devices. Somebody who was removed can still write, and date it back. So a
/// removal says what was known of them, others add what they knew, and no more than that counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cut {
    pub removal: Hash,
    pub time: i64,
    /// The device that wrote it.
    pub by: Agent,
    devices: BTreeSet<Agent>,
    knew: BTreeSet<Short>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rekey {
    pub key: KeyId,
    /// The key wrapped for each device.
    pub wrapped: Vec<(Agent, serde_bytes::ByteBuf)>,
}

/// What somebody with an invitation says about themselves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    pub name: String,
    pub keys: DevicePublic,
    /// Answers a quiet invitation, see [`crate::own::proof`].
    #[serde(default)]
    pub proof: ByteBuf,
}

/// Goes with a confirmation, readable by all: the keys inside are wrapped for the new device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Admission {
    pub request: Hash,
    pub keys: Vec<KeyId>,
    #[serde(with = "serde_bytes")]
    pub wrapped: Vec<u8>,
}

pub fn encode<T: Serialize>(value: &T) -> Vec<u8> {
    rmp_serde::to_vec_named(value).expect("plain data can always be written")
}

pub fn decode<T: for<'a> Deserialize<'a>>(bytes: &[u8]) -> Result<T, Error> {
    rmp_serde::from_slice(bytes).map_err(|_| Error::Damaged)
}

pub fn seal_request(invite: &[u8; 16], secret: &InviteSecret, author: &Agent, request: &Request) -> Result<Vec<u8>, Error> {
    let mut out = invite.to_vec();
    out.extend(secret.seal(author, &encode(request))?);
    Ok(out)
}

pub fn open_request(ring: &KeyRing, author: &Agent, sealed: &[u8]) -> Result<([u8; 16], Request), Error> {
    let (invite, rest) = sealed.split_first_chunk::<16>().ok_or(Error::Damaged)?;
    ring.keys()
        .iter()
        .find_map(|key| key.invitation(invite).open(author, rest).ok())
        .ok_or(Error::Damaged)
        .and_then(|plain| Ok((*invite, decode(&plain)?)))
}

#[derive(Clone, Debug)]
pub struct Item {
    pub hash: Hash,
    pub author: Agent,
    /// Microseconds since 1970, by the author's clock.
    pub time: i64,
    pub said: Said,
}

#[derive(Clone, Debug)]
pub enum Said {
    Fact(Fact),
    Request { invite: [u8; 16], request: Request },
    Confirmation { member: Agent, own: bool, admission: Admission },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Head,
    Admin,
    Member,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub id: PersonId,
    pub name: String,
    pub invited_by: Option<PersonId>,
    pub role: Role,
    pub since: i64,
    /// When the person opened the app last.
    pub opened: i64,
    pub removed: Option<i64>,
    /// A small picture of them, and since when.
    pub face: Option<(i64, Vec<u8>)>,
    /// When they last chose a picture, or none.
    pub faced: i64,
}

/// A profile picture is small; nobody may burden the others with more.
pub const MAX_FACE: usize = 100_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub person: PersonId,
    pub keys: DevicePublic,
    pub since: i64,
    pub removed: Option<i64>,
    has_keys: BTreeSet<KeyId>,
    /// The confirmation that let it in and the device that wrote it. The founding one has none.
    let_in: Option<(Hash, Agent)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asking {
    pub request: Hash,
    pub device: Agent,
    pub name: String,
    pub keys: DevicePublic,
    pub invited_by: PersonId,
    /// A further device of the inviting person, who alone may let it in.
    pub own: bool,
    pub invite: [u8; 16],
    /// Nobody is asked about it: the app answers by itself if the proof is right.
    pub quiet: bool,
    pub proof: ByteBuf,
    /// Too late from then on.
    pub until: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Album {
    pub id: AlbumId,
    pub network: [u8; 32],
    pub title: String,
    pub year: Option<i32>,
    pub by: PersonId,
    pub since: i64,
    pub deleted: Option<i64>,
    /// Given up: no album any more, but its pictures stay, outside of any album.
    pub loose: bool,
    /// How many pictures each device has completely.
    pub has: BTreeMap<Agent, u32>,
    /// Who asked to take it off their device, and who promised to keep it for them.
    pub drops: BTreeMap<Agent, (i64, BTreeSet<Agent>)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Takeover {
    pub by: PersonId,
    pub effective: i64,
}

/// For the cards above the timeline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    Joined(PersonId),
    NewDevice(PersonId),
    Removed { person: PersonId, by: PersonId },
}

#[derive(Clone, Debug, Default)]
pub struct Family {
    pub name: String,
    pub people: BTreeMap<PersonId, Person>,
    pub devices: BTreeMap<Agent, Device>,
    pub asking: Vec<Asking>,
    pub albums: BTreeMap<AlbumId, Album>,
    /// Key in an album network → device.
    pub seats: BTreeMap<Agent, Agent>,
    /// What new things are sealed with.
    pub key: KeyId,
    pub takeover: Option<Takeover>,
    /// Since when the family is about to end.
    pub dissolved: Option<i64>,
    pub news: Vec<(i64, News)>,
    /// By device: what it last told the others of the same person.
    pub own: BTreeMap<Agent, Vec<(Agent, ByteBuf)>>,
    invites: BTreeMap<[u8; 16], Invited>,
    used: BTreeSet<[u8; 16]>,
    requests: BTreeMap<Hash, (Agent, [u8; 16], Request)>,
    declined: BTreeSet<Hash>,
    removals: BTreeMap<PersonId, (PersonId, i64)>,
    keys: BTreeSet<KeyId>,
    /// Who made the current key. Whoever goes must not know the one that follows.
    key_by: Option<Agent>,
    now: i64,
    /// Confirmations that do not count, see [`Self::doubt`].
    void: BTreeSet<Hash>,
    /// What counted and [`Fact::weighs`], by device.
    pub weighty: BTreeMap<Agent, Vec<Hash>>,
    /// By device: what does not count because nobody has said that they knew it.
    pub unheard: Vec<(Agent, Hash)>,
    cuts: Vec<Cut>,
    /// All removals that counted and say what was known.
    ends: Vec<Cut>,
    /// By which removal a device went.
    gone_by: BTreeMap<Agent, (Hash, Agent)>,
    vouched: Vec<(Agent, Short)>,
}

#[derive(Clone, Copy, Debug)]
struct Invited {
    by: PersonId,
    own: bool,
    quiet: bool,
    since: i64,
}

/// A clock may be this much ahead. What is dated later can wait until then.
const AHEAD: i64 = 60 * 60_000_000;

impl Family {
    /// `first` is the key the family was founded with, known from the founding device onwards.
    pub fn replay(founder: Agent, first: KeyId, mut items: Vec<Item>, now: i64) -> Self {
        items.sort_by_key(|i| (i.time, i.hash));
        // Which removals count decides what else counts, possibly other removals. They are settled
        // one by one, first those that no other open one calls into question.
        let (mut cuts, mut dropped): (Vec<Cut>, BTreeSet<Hash>) = Default::default();
        loop {
            let family = Self::replay_with(founder, first, &items, now, &cuts);
            let stands = |c: &Cut| family.ends.iter().any(|e| e.removal == c.removal);
            if let Some(at) = cuts.iter().position(|c| !stands(c)) {
                dropped.insert(cuts.remove(at).removal);
                continue;
            }
            let open: Vec<&Cut> = family.ends.iter().filter(|e| !dropped.contains(&e.removal) && !cuts.iter().any(|c| c.removal == e.removal)).collect();
            let doubted = |e: &Cut| open.iter().any(|o| o.devices.contains(&e.by) && !o.knew.contains(&short(&e.removal)));
            let mutual = |e: &Cut| open.iter().any(|o| o.devices.contains(&e.by) && e.devices.contains(&o.by));
            if let Some(next) = open.iter().find(|e| !doubted(e)).or_else(|| open.iter().find(|e| mutual(e))).or(open.first()) {
                cuts.push((*next).clone());
                continue;
            }
            let mut more = false;
            for (device, item) in &family.vouched {
                for cut in cuts.iter_mut().filter(|c| c.devices.contains(device)) {
                    more |= cut.knew.insert(*item);
                }
            }
            if !more {
                return family;
            }
        }
    }

    fn replay_with(founder: Agent, first: KeyId, items: &[Item], now: i64, cuts: &[Cut]) -> Self {
        let mut void = BTreeSet::new();
        loop {
            let known = void.len();
            let family = Self::replay_without(founder, first, items, now, void, cuts);
            if family.void.len() == known {
                return family;
            }
            void = family.void;
        }
    }

    fn replay_without(founder: Agent, first: KeyId, items: &[Item], now: i64, void: BTreeSet<Hash>, cuts: &[Cut]) -> Self {
        let mut family = Self { key: first, keys: [first].into(), now, void, cuts: cuts.to_vec(), ..Self::default() };
        // Requests stand on their own: whoever judges them may have a clock that runs behind.
        for item in items {
            if let Said::Request { invite, request } = &item.said {
                family.requests.insert(item.hash, (item.author, *invite, request.clone()));
            }
        }
        // What somebody says before their confirmation, by a slower clock, waits for it.
        let mut waiting: BTreeMap<Agent, Vec<&Item>> = BTreeMap::new();
        for item in items {
            // A clock set forward must not make the notice any shorter.
            family.pass_to(item.time.min(now));
            let mut next = vec![item];
            while let Some(item) = next.pop() {
                let known = family.devices.contains_key(&item.author) || (item.author == founder && matches!(item.said, Said::Fact(Fact::Founded { .. })));
                if known {
                    if let Some(admitted) = family.take(item, founder) {
                        next.extend(waiting.remove(&admitted).unwrap_or_default().into_iter().rev());
                    }
                } else if !matches!(item.said, Said::Request { .. }) {
                    waiting.entry(item.author).or_default().push(item);
                }
            }
        }
        family.pass_to(now);
        family.albums.retain(|_, a| a.deleted.is_none_or(|t| now < t + BIN));
        family.asking = family.still_asking();
        family
    }

    fn still_asking(&self) -> Vec<Asking> {
        self.requests
            .iter()
            .filter(|(hash, (device, invite, _))| {
                !self.declined.contains(*hash) && !self.used.contains(invite) && !self.devices.contains_key(device)
            })
            .filter_map(|(hash, (device, invite, request))| {
                let Invited { by: invited_by, own, quiet, since } = *self.invites.get(invite)?;
                self.active(&invited_by).then(|| Asking {
                    request: *hash,
                    device: *device,
                    name: request.name.clone(),
                    keys: request.keys.clone(),
                    invited_by,
                    own,
                    invite: *invite,
                    quiet,
                    proof: request.proof.clone(),
                    until: (own && !quiet).then_some(since + OWN_CODE),
                })
            })
            .collect()
    }

    pub fn active(&self, person: &PersonId) -> bool {
        self.people.get(person).is_some_and(|p| p.removed.is_none())
    }

    pub fn admin(&self, person: &PersonId) -> bool {
        self.people.get(person).is_some_and(|p| p.removed.is_none() && p.role != Role::Member)
    }

    pub fn head(&self) -> Option<PersonId> {
        self.people.values().find(|p| p.role == Role::Head).map(|p| p.id)
    }

    /// Whether the person went of their own accord.
    pub fn left(&self, person: &PersonId) -> bool {
        self.removals.get(person).is_some_and(|(by, _)| by == person)
    }

    /// Who becomes head if nobody was named: an admin if there is one, and who has been here longest.
    pub fn next_head(&self) -> Option<PersonId> {
        let others = self.people.values().filter(|p| p.removed.is_none() && p.role != Role::Head);
        others.min_by_key(|p| (p.role != Role::Admin, p.since, p.id)).map(|p| p.id)
    }

    /// Who spoke with this key in an album network at that time.
    pub fn speaker(&self, seat: &Agent, time: i64) -> Option<PersonId> {
        let device = self.devices.get(self.seats.get(seat)?)?;
        let person = self.people.get(&device.person)?;
        let gone = [device.removed, person.removed].into_iter().flatten().min();
        gone.is_none_or(|gone| time < gone).then_some(person.id)
    }

    /// Who has this key in an album network, whether still in the family or not.
    pub fn owner(&self, seat: &Agent) -> Option<PersonId> {
        Some(self.devices.get(self.seats.get(seat)?)?.person)
    }

    /// Whether something that weighs may count: everything by a device that is still here, and of
    /// others only what was known when they went.
    fn heard(&self, device: &Agent, hash: &Hash) -> bool {
        self.cuts.iter().filter(|c| c.devices.contains(device)).all(|c| c.removal == *hash || c.knew.contains(&short(hash)))
    }

    /// The same for what was said in an album network.
    pub fn heard_in_album(&self, seat: &Agent, hash: &Hash) -> bool {
        self.seats.get(seat).is_some_and(|device| self.heard(device, hash))
    }

    /// When the device was removed, for those who knew more of it than whoever did that.
    pub fn end_of(&self, device: &Agent) -> Option<i64> {
        self.cuts.iter().filter(|c| c.devices.contains(device)).map(|c| c.time).min()
    }

    fn end(&mut self, devices: BTreeSet<Agent>, knew: &Option<ByteBuf>, removal: Hash, by: Agent, time: i64) {
        for device in &devices {
            self.gone_by.entry(*device).or_insert((removal, by));
        }
        if let Some(knew) = knew {
            let knew = knew.as_chunks::<16>().0.iter().copied().collect();
            self.ends.push(Cut { removal, time, by, devices, knew });
        }
    }

    fn devices_of(&self, person: &PersonId) -> BTreeSet<Agent> {
        self.devices.iter().filter(|(_, d)| d.person == *person && d.removed.is_none()).map(|(a, _)| *a).collect()
    }

    /// Whether the author removed whoever removed them, without knowing: then both are out.
    fn both(&self, item: &Item) -> bool {
        let Some((removal, by)) = self.gone_by.get(&item.author) else { return false };
        let Some(other) = self.devices.get(by).filter(|_| *by != item.author) else { return false };
        match &item.said {
            Said::Fact(Fact::Remove { person, knew, .. }) => {
                let time = self.people.get(&self.devices[&item.author].person).and_then(|p| p.removed).unwrap_or(item.time);
                let unknown = knew.as_ref().map_or((item.time - time).abs() <= AT_ONCE, |k| !knows(k, removal));
                *person == other.person && other.person != self.devices[&item.author].person && !self.admin(person) && unknown
            }
            Said::Fact(Fact::RemoveDevice { device, knew, .. }) => device == by && other.person == self.devices[&item.author].person && knew.as_ref().is_some_and(|k| !knows(k, removal)),
            _ => false,
        }
    }

    pub fn devices_now(&self) -> impl Iterator<Item = (&Agent, &Device)> {
        self.devices.iter().filter(|(_, d)| d.removed.is_none() && self.active(&d.person))
    }

    /// Devices that lack a family key, because two things happened at once.
    pub fn lacking(&self) -> Vec<(Agent, KeyId)> {
        self.devices_now().flat_map(|(a, d)| self.keys.difference(&d.has_keys).map(|k| (*a, *k))).collect()
    }

    /// Whether an admin may ask to take over now.
    pub fn may_take_over(&self, person: &PersonId, now: i64) -> bool {
        let absent = self.head().and_then(|h| self.people.get(&h)).is_some_and(|h| h.opened + ABSENT <= now);
        absent && self.takeover.is_none() && self.admin(person) && self.head() != Some(*person)
    }

    fn pass_to(&mut self, time: i64) {
        if let Some(t) = self.takeover.take_if(|t| t.effective <= time) {
            self.crown(t.by, Role::Member);
        }
    }

    fn crown(&mut self, person: PersonId, before: Role) {
        if !self.admin(&person) {
            return;
        }
        for p in self.people.values_mut() {
            if p.role == Role::Head {
                p.role = before;
            }
            if p.id == person {
                p.role = Role::Head;
            }
        }
    }

    fn admit(&mut self, agent: Agent, person: PersonId, keys: &DevicePublic, has: &[KeyId], since: i64, let_in: Option<(Hash, Agent)>) {
        self.devices.insert(
            agent,
            Device { person, keys: keys.clone(), since, removed: None, has_keys: has.iter().copied().collect(), let_in },
        );
    }

    fn is_gone(&self, device: &Agent) -> bool {
        self.devices.get(device).is_none_or(|d| d.removed.is_some() || !self.active(&d.person))
    }

    /// Whether somebody who went made the current key and so could go on reading.
    pub fn needs_new_key(&self) -> bool {
        self.key_by.is_some_and(|by| self.is_gone(&by))
    }

    /// Somebody who was removed can still write, and date it back to when they were allowed to let
    /// people in. Whoever made the new key did not know of that device, or it would have got the
    /// key. So it is not let in, and the others are asked again.
    fn doubt(&mut self, me: PersonId, rekey: &Rekey) {
        let knew: BTreeSet<&Agent> = rekey.wrapped.iter().map(|(a, _)| a).collect();
        let doubtful: Vec<Hash> = self
            .devices
            .iter()
            .filter(|(agent, d)| !knew.contains(agent) && d.removed.is_none() && self.active(&d.person))
            // Nobody gets rid of an admin by pretending not to know them.
            .filter(|(_, d)| d.person == me || !self.admin(&d.person))
            .filter_map(|(_, d)| d.let_in.filter(|(_, by)| self.is_gone(by)).map(|(hash, _)| hash))
            .collect();
        self.void.extend(doubtful);
    }

    fn rekey(&mut self, rekey: &Rekey, current: bool, by: Agent) {
        // A key nobody new gets would lock the family out; only a fresh one becomes current.
        if self.keys.insert(rekey.key) && current {
            self.key = rekey.key;
            self.key_by = Some(by);
        }
        for (agent, _) in &rekey.wrapped {
            if let Some(device) = self.devices.get_mut(agent) {
                device.has_keys.insert(rekey.key);
            }
        }
    }

    /// Applies one item. Returns the device it let in, if any.
    fn take(&mut self, item: &Item, founder: Agent) -> Option<Agent> {
        let time = item.time;
        if let Said::Fact(Fact::Founded { family, name, keys }) = &item.said {
            if item.author == founder && self.people.is_empty() {
                self.name = family.clone();
                self.people.insert(
                    founder,
                    Person { id: founder, name: name.clone(), invited_by: None, role: Role::Head, since: time, opened: time, removed: None, face: None, faced: 0 },
                );
                let first = self.key;
                self.admit(founder, founder, keys, &[first], time, None);
                return Some(founder);
            }
            return None;
        }
        let device = self.devices.get(&item.author)?;
        let me = device.person;
        let out = device.removed.is_some() || !self.active(&me);
        let weighs = matches!(&item.said, Said::Fact(fact) if fact.weighs());
        // An answer to one's own removal is the one thing that cannot be told apart.
        let heard = !weighs || self.heard(&item.author, &item.hash) || matches!(&item.said, Said::Fact(Fact::Remove { .. } | Fact::RemoveDevice { .. })) && self.answers(item);
        if out {
            if heard && self.both(item) {
                match &item.said {
                    Said::Fact(Fact::Remove { person, knew, .. }) => {
                        self.end(self.devices_of(person), knew, item.hash, item.author, time);
                        self.remove(*person, me, time);
                    }
                    Said::Fact(Fact::RemoveDevice { device, knew, .. }) => {
                        self.end([*device].into(), knew, item.hash, item.author, time);
                        if let Some(d) = self.devices.get_mut(device) {
                            d.removed.get_or_insert(time);
                        }
                    }
                    _ => {}
                }
            }
            return None;
        }
        if !heard {
            self.unheard.push((item.author, item.hash));
            return None;
        }
        if weighs {
            self.weighty.entry(item.author).or_default().push(item.hash);
        }
        match &item.said {
            Said::Request { .. } => {}
            Said::Confirmation { member, own, admission } => return self.confirm(me, *member, *own, admission, item),
            Said::Fact(fact) => self.apply(fact, item.author, me, time, item.hash),
        }
        None
    }

    /// Whether this removes the one whose removal ended the author.
    fn answers(&self, item: &Item) -> bool {
        self.cuts.iter().filter(|c| c.devices.contains(&item.author)).any(|c| match &item.said {
            Said::Fact(Fact::Remove { person, .. }) => self.devices.get(&c.by).is_some_and(|d| d.person == *person) && !self.admin(person),
            Said::Fact(Fact::RemoveDevice { device, .. }) => *device == c.by,
            _ => false,
        })
    }

    fn confirm(&mut self, me: PersonId, member: Agent, own: bool, admission: &Admission, item: &Item) -> Option<Agent> {
        let time = item.time;
        if self.void.contains(&item.hash) {
            return None;
        }
        let (device, invite, request) = self.requests.get(&admission.request)?.clone();
        let Invited { by: invited_by, own: for_own, .. } = *self.invites.get(&invite)?;
        let allowed = if own { for_own && invited_by == me } else { !for_own && self.admin(&me) };
        if !allowed || device != member || self.devices.contains_key(&member) || !self.used.insert(invite) {
            return None;
        }
        if own {
            self.news.push((time, News::NewDevice(me)));
        } else {
            self.people.insert(
                member,
                Person { id: member, name: request.name, invited_by: Some(invited_by), role: Role::Member, since: time, opened: time, removed: None, face: None, faced: 0 },
            );
            self.news.push((time, News::Joined(member)));
        }
        self.admit(member, if own { me } else { member }, &request.keys, &admission.keys, time, Some((item.hash, item.author)));
        Some(member)
    }

    fn remove(&mut self, person: PersonId, by: PersonId, time: i64) {
        if let Some(p) = self.people.get_mut(&person) {
            p.removed = Some(time);
            p.role = Role::Member;
            self.removals.insert(person, (by, time));
            self.news.push((time, News::Removed { person, by }));
            self.takeover.take_if(|t| t.by == person);
        }
    }

    fn apply(&mut self, fact: &Fact, device: Agent, me: PersonId, time: i64, hash: Hash) {
        let admin = self.admin(&me);
        let head = self.head() == Some(me);
        match fact {
            Fact::Founded { .. } => {}
            Fact::Own { to } => {
                self.own.insert(device, to.clone());
            }
            Fact::Name { name } => self.people.get_mut(&me).expect("active").name = name.clone(),
            Fact::Face { picture } => {
                if picture.len() <= MAX_FACE {
                    let person = self.people.get_mut(&me).expect("active");
                    person.face = (!picture.is_empty()).then(|| (time, picture.clone()));
                    person.faced = time;
                }
            }
            Fact::Invite { id, own, quiet } => {
                self.invites.entry(*id).or_insert(Invited { by: me, own: *own, quiet: *quiet, since: time });
            }
            Fact::Decline { request } => {
                let invite = self.requests.get(request).and_then(|(_, invite, _)| self.invites.get(invite));
                if invite.is_some_and(|i| if i.own { i.by == me } else { admin }) {
                    self.declined.insert(*request);
                }
            }
            Fact::Remove { person, keys, knew } => {
                // Admins cannot be removed; everybody but the head may leave.
                if self.active(person) && if *person == me { !head } else { !self.admin(person) } {
                    self.end(self.devices_of(person), knew, hash, device, time);
                    self.remove(*person, me, time);
                    self.rekey(keys, true, device);
                    if *person != me {
                        self.doubt(me, keys);
                    }
                }
            }
            Fact::RemoveDevice { device: gone, keys, knew } => {
                let others = self.devices.iter().any(|(a, d)| a != gone && d.person == me && d.removed.is_none());
                if let Some(d) = self.devices.get_mut(gone).filter(|d| d.person == me && d.removed.is_none() && others) {
                    d.removed = Some(time);
                    self.end([*gone].into(), knew, hash, device, time);
                    self.rekey(keys, true, device);
                    self.doubt(me, keys);
                }
            }
            Fact::Rekey(keys) => {
                if self.keys.contains(&keys.key) {
                    self.rekey(keys, false, device);
                }
            }
            // Several may notice at once; the first one counts. Whoever never got the key could
            // not say anything any more and may make one, too.
            Fact::NewKey(keys) => {
                let needed = self.needs_new_key() || self.devices.get(&device).is_some_and(|d| !d.has_keys.contains(&self.key));
                self.rekey(keys, needed, device);
                if needed {
                    self.doubt(me, keys);
                }
            }
            Fact::Admin { person, on } => {
                if let Some(p) = self.people.get_mut(person).filter(|p| head && *person != me && p.removed.is_none()) {
                    p.role = if *on { Role::Admin } else { Role::Member };
                    if !on {
                        self.takeover.take_if(|t| t.by == *person);
                    }
                }
            }
            Fact::Head { person } => {
                if head && *person != me {
                    self.crown(*person, Role::Admin);
                }
            }
            Fact::Takeover => {
                if time <= self.now + AHEAD && self.may_take_over(&me, time) {
                    self.takeover = Some(Takeover { by: me, effective: time + NOTICE });
                }
            }
            // The head stays, or the admin thinks better of it.
            Fact::TakeoverStop => {
                self.takeover.take_if(|t| head || t.by == me);
            }
            Fact::Rename { family } => {
                if admin && !family.trim().is_empty() {
                    self.name = family.clone();
                }
            }
            Fact::Dissolve { on } => {
                if head {
                    self.dissolved = on.then_some(time);
                }
            }
            Fact::Opened if time > self.now + AHEAD => {}
            Fact::Opened => {
                let person = self.people.get_mut(&me).expect("active");
                person.opened = person.opened.max(time);
            }
            Fact::Album { id, network, title, year } => {
                self.albums.entry(*id).or_insert(Album {
                    id: *id,
                    network: *network,
                    title: title.clone(),
                    year: *year,
                    by: me,
                    since: time,
                    deleted: None,
                    loose: false,
                    has: BTreeMap::new(),
                    drops: BTreeMap::new(),
                });
            }
            Fact::Title { album, title } => self.album(album, |a| a.title = title.clone()),
            Fact::DeleteAlbum { album } if admin => self.album(album, |a| a.deleted = Some(time)),
            // After thirty days the first devices have already let go of it.
            Fact::RestoreAlbum { album } if admin => self.album(album, |a| {
                a.deleted.take_if(|t| time < *t + BIN);
            }),
            Fact::DeleteAlbum { .. } | Fact::RestoreAlbum { .. } => {}
            Fact::GiveUp { album } => self.album(album, |a| a.loose |= (admin || a.by == me) && a.year.is_none()),
            Fact::Seat { album, agent, proof } => {
                if good(agent, &seat_words(album, &device), proof) {
                    self.seats.insert(*agent, device);
                }
            }
            Fact::Knew { device: of, items } => {
                // Nobody vouches for themselves, and nobody can know what was before their time.
                let other = self.devices.get(of).is_some_and(|d| d.person != me);
                let long = self.cuts.iter().any(|c| c.devices.contains(of) && self.devices[&device].since < c.time);
                if other && long {
                    self.vouched.extend(items.as_chunks::<16>().0.iter().map(|i| (*of, *i)));
                }
            }
            Fact::Has { album, pictures } => self.album(album, |a| {
                a.has.insert(device, *pictures);
                // It came back, or the person changed their mind.
                a.drops.remove(&device);
            }),
            Fact::MayDrop { album } => self.album(album, |a| {
                // Whoever wants to let go no longer counts as somebody who keeps it.
                a.has.remove(&device);
                a.drops.values_mut().for_each(|(_, keepers)| {
                    keepers.remove(&device);
                });
                a.drops.insert(device, (time, BTreeSet::new()));
            }),
            Fact::Keep { album, to } => self.album(album, |a| {
                // Who promised to keep it and later asks to drop it needs a promise of their own.
                if !a.drops.contains_key(&device) {
                    if let Some((_, keepers)) = a.drops.get_mut(to) {
                        keepers.insert(device);
                    }
                }
            }),
        }
    }

    fn album(&mut self, id: &AlbumId, change: impl FnOnce(&mut Album)) {
        if let Some(album) = self.albums.get_mut(id) {
            change(album);
        }
    }
}
