//! Runs a family on this device: says things, notices what others said and acts on it.
use crate::net::{hex, Conductor, Content, Net, Servers};
use crate::store::{AlbumPlace, Arrived, Dropped, Place, Saved, Store, Waiting};
use crate::{fail, Result};
use family_album_core::album::{self, Contents, Picture, Shown};
use family_album_core::family::{self, decode, encode, open_request, seal_request, Admission, Asking, Family, Rekey, Request, Said};
use family_album_core::keys::{seal, DevicePublic, DeviceSecret, InviteSecret, KeyId, KeyRing};
use family_album_core::signed::{seat_words, Signed};
use family_album_core::original::{random, FamilyKey, Header, PieceCipher, PIECE_LEN};
use family_album_core::own::{self, Offer, Own, Seen};
use family_album_core::ticket::Ticket;
use family_album_core::{Agent, AlbumId, Hash, PersonId};
use serde_bytes::ByteBuf;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{Read, Seek};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_micros() as i64)
}

/// What was said in one network, in order of arrival.
#[derive(Default)]
struct Log {
    known: HashSet<Hash>,
    items: Vec<Arrived>,
}

impl Log {
    fn new(items: Vec<Arrived>) -> Self {
        Self { known: items.iter().map(|i| i.item.hash).collect(), items }
    }
}

struct Open {
    net: Net,
    app: String,
    log: Log,
    pub contents: Contents,
    /// When each picture got here, for "new".
    arrived: HashMap<Hash, i64>,
}

#[derive(Default)]
pub struct State {
    pub saved: Saved,
    ring: KeyRing,
    net: Option<Net>,
    log: Log,
    pub family: Family,
    albums: BTreeMap<AlbumId, Open>,
    /// Whose device is in touch right now, and whether pictures are flowing.
    pub around: BTreeMap<PersonId, bool>,
    /// Since when it is known here that this person has left.
    left: Option<Instant>,
    /// Since when the current family key is missing here, and whether something was done about it.
    lost: Option<(Instant, bool)>,
    /// Whether another device of this person is in touch.
    company: bool,
    /// What the devices of this person last told each other, this one included.
    pub own: BTreeMap<Agent, Own>,
    /// What the person has looked at on their other devices.
    elsewhere: Seen,
}

/// Marks what somebody did in an album. News of the family itself have no album.
fn mark(album: Option<&AlbumId>, by: &PersonId) -> u64 {
    let (a, b) = (album.map_or(0, |a| short(a)), short(by));
    a.rotate_left(1) ^ b
}

pub fn short(long: &[u8]) -> u64 {
    u64::from_be_bytes(long[..8].try_into().expect("ids are longer"))
}

/// So long the others get to hear that somebody left.
const GOODBYE: Duration = Duration::from_secs(8);
/// Nobody came by for so long: then it ends without them.
const GIVE_UP: i64 = 30 * family::DAY;

/// What was last seen of the connection to a device.
struct Line {
    got: u64,
    all: u64,
    looked: Instant,
    heard: Option<Instant>,
    flowed: Option<Instant>,
}

/// So much may come before missing pieces are looked for again, and so long may pass.
const A_PIECE: u64 = 200_000;
const LOOK_ANYWAY: Duration = Duration::from_secs(10);
/// Devices in touch exchange a few words every two seconds.
const SILENT: Duration = Duration::from_secs(12);
/// More than these words: bytes per second.
const FLOW: f64 = 60_000.0;

/// Says which step holds everything up.
async fn timed<T>(step: &str, work: impl std::future::Future<Output = T>) -> T {
    let mut work = std::pin::pin!(work);
    let started = Instant::now();
    loop {
        match tokio::time::timeout(Duration::from_secs(10), &mut work).await {
            Ok(done) => return done,
            Err(_) => tracing::error!("{step} takes {:?} already", started.elapsed()),
        }
    }
}

pub struct Engine {
    conductor: Conductor,
    store: Store,
    state: RwLock<State>,
    /// Only one thing at a time changes what is said.
    working: tokio::sync::Mutex<()>,
    /// Pieces already seen of pictures that are not complete yet.
    partly: Mutex<HashMap<Hash, usize>>,
    /// When missing pieces were last looked for to the end, and how much had been received by then.
    counted: Mutex<Option<(Instant, u64)>>,
    /// How many were looked at when there was no time for all, to go on from there.
    turn: AtomicUsize,
    lines: Mutex<HashMap<String, Line>>,
    /// When this device last told others which pictures it got.
    told: Mutex<Option<Instant>>,
    /// Pictures neither come nor go; the family itself stays in step.
    held: AtomicBool,
    /// The last pieces opened, so that a video does not decrypt each piece over and over.
    pieces: Mutex<Vec<((Hash, u32), std::sync::Arc<Vec<u8>>)>>,
}

/// What the app knows about a file before it goes in.
pub struct New {
    pub preview: Vec<u8>,
    pub taken: i64,
    pub width: u32,
    pub height: u32,
    pub video_seconds: Option<u32>,
    pub mime: String,
}

impl State {
    /// Whether the invitation this device is waiting with is too old, or somebody else was let in with it. Whoever
    /// waits cannot read anything yet, but the number of the invitation lies open in each request.
    pub fn spent(&self) -> bool {
        let (Some(waiting), Some(net)) = (&self.saved.waiting, &self.net) else { return false };
        if waiting.own && waiting.token.is_none() && now() > waiting.since + family::OWN_CODE {
            return true;
        }
        let items = || self.log.items.iter().map(|i| &i.item);
        let others: HashSet<Agent> = items()
            .filter(|i| i.author != net.agent && matches!(&i.content, Content::Request(data) if data.starts_with(&waiting.invite)))
            .map(|i| i.author)
            .collect();
        items().any(|i| matches!(&i.content, Content::Confirmation { member, .. } if others.contains(member)))
    }

    /// Whom this person may answer: new people as an admin, and devices of their own while the code is fresh.
    pub fn asking(&self) -> impl Iterator<Item = &Asking> {
        let (me, now) = (self.me(), now());
        let admin = me.is_some_and(|me| self.family.admin(&me));
        self.family.asking.iter().filter(|a| !a.quiet).filter(move |a| if a.own { Some(a.invited_by) == me } else { admin }).filter(move |a| a.until.is_none_or(|t| now < t))
    }

    pub fn me(&self) -> Option<PersonId> {
        self.family.devices.get(&self.net.as_ref()?.agent).map(|d| d.person)
    }

    pub fn device(&self) -> Option<Agent> {
        self.net.as_ref().map(|n| n.agent)
    }

    pub fn album(&self, id: &AlbumId) -> Option<&Contents> {
        self.albums.get(id).map(|a| &a.contents)
    }

    pub fn picture(&self, album: &AlbumId, picture: &Hash) -> Option<&Shown> {
        let all = self.album(album)?;
        all.pictures.get(picture).or_else(|| all.bin.get(picture).map(|b| &b.shown))
    }

    /// Whether this device belongs to the family. Only then does anybody listen to it.
    pub fn inside(&self) -> bool {
        let Some(me) = self.device().filter(|_| self.saved.waiting.is_none()) else { return false };
        self.family.devices_now().any(|(a, _)| *a == me)
    }

    /// Whether only this device was taken out, and the person is still there with another one Leaving is something else.
    pub fn put_out(&self) -> bool {
        let here = self.device().filter(|_| self.saved.waiting.is_none() && self.saved.leaving.is_none()).and_then(|d| self.family.devices.get(&d));
        here.is_some_and(|d| d.removed.is_some() && self.family.active(&d.person))
    }

    /// Further devices of this person.
    pub fn more_devices(&self) -> bool {
        let (device, me) = (self.device(), self.me());
        self.family.devices_now().any(|(a, d)| Some(d.person) == me && Some(*a) != device)
    }

    /// The further devices of this person that have said something.
    pub fn others(&self) -> impl Iterator<Item = (&Agent, &Own)> {
        let device = self.device();
        self.own.iter().filter(move |(a, _)| Some(**a) != device)
    }

    fn read_own(&mut self) {
        let (Some(device), Some(me)) = (self.device(), self.me()) else { return };
        let Ok(secret) = DeviceSecret::from_bytes(&self.saved.device) else { return };
        let mine = self.family.devices_now().filter(|(_, d)| d.person == me);
        self.own = mine.filter_map(|(a, _)| Some((*a, Own::open(self.family.own.get(a)?, &device, &secret)?))).collect();
        let mut elsewhere = Seen::default();
        self.others().for_each(|(_, own)| elsewhere.join(&own.seen));
        self.elsewhere = elsewhere;
    }

    /// Whether the person has not looked at this yet, on none of their devices.
    pub fn is_new(&self, album: &AlbumId, hash: &Hash, by: &PersonId, time: i64) -> bool {
        self.arrived(album, hash) > self.saved.seen && !self.elsewhere.has(mark(Some(album), by), time)
    }

    pub fn is_news(&self, time: i64) -> bool {
        time > self.saved.seen && !self.elsewhere.has(0, time)
    }

    pub fn text_is_new(&self, text: u64) -> bool {
        !self.saved.looked.texts.contains(&text) && !self.elsewhere.texts.contains(&text)
    }

    pub fn visited(&self) -> bool {
        self.saved.visited || self.elsewhere.visited
    }

    /// The person has looked at everything that is here now.
    fn look(&mut self) {
        let mut looked = std::mem::take(&mut self.saved.looked);
        for (id, album) in &self.albums {
            album.contents.pictures.values().for_each(|p| looked.look(mark(Some(id), &p.by), p.since));
            album.contents.comments.iter().for_each(|c| looked.look(mark(Some(id), &c.by), c.time));
        }
        if let Some(last) = self.family.news.iter().map(|(time, _)| *time).max() {
            looked.look(0, last);
        }
        self.saved.looked = looked;
        self.saved.seen = now();
    }

    /// Nobody else would notice if this person were gone.
    fn alone(&self) -> bool {
        let me = self.me().filter(|me| self.saved.waiting.is_none() && self.family.active(me));
        me.is_none_or(|me| !self.family.people.keys().any(|p| *p != me && self.family.active(p)))
    }

    /// Days until the family is gone for everybody.
    pub fn ends(&self) -> Option<u32> {
        self.family.dissolved.map(|_| ((self.saved.ends_since.unwrap_or_else(now) + family::BIN - now()).max(0) as u64).div_ceil(family::DAY as u64) as u32)
    }

    /// Pictures that nobody else in the family has yet, as far as known.
    pub fn only_here(&self) -> usize {
        let me = self.me();
        let open = self.albums.iter().filter(|(id, _)| self.family.albums.get(*id).is_some_and(|a| a.deleted.is_none()));
        let others = |who: &std::collections::BTreeSet<PersonId>| who.iter().any(|p| Some(*p) != me && self.family.active(p));
        // One's own tablet may have everything, too.
        let elsewhere = |id: &AlbumId, n: usize| self.family.devices_now().any(|(a, _)| Some(*a) != self.device() && self.family.albums[id].has.get(a).is_some_and(|has| *has as usize == n));
        open.filter(|(id, a)| !elsewhere(id, a.contents.pictures.len())).map(|(_, a)| a.contents.pictures.keys().filter(|p| self.saved.complete.contains(*p) && !a.contents.got.get(*p).is_some_and(others)).count()).sum()
    }

    pub fn arrived(&self, album: &AlbumId, picture: &Hash) -> i64 {
        self.albums.get(album).and_then(|a| a.arrived.get(picture).copied()).unwrap_or(0)
    }

    /// The confirmation to show in the family network, the stronger one if there are two.
    fn proof(&self) -> Option<Hash> {
        let me = self.device()?;
        let mine = self.log.items.iter().filter_map(|i| match &i.item.content {
            Content::Confirmation { member, admin, .. } if *member == me => Some((*admin, i.item.hash)),
            _ => None,
        });
        mine.max().map(|(_, hash)| hash)
    }

    fn key(&self) -> Result<&FamilyKey> {
        self.ring.get(&self.family.key).ok_or_else(|| fail("the current family key has not arrived yet"))
    }

    /// What is known here of devices that are about to be removed. Anything else they say later,
    /// dated back, then does not count.
    fn heard_of(&self, gone: impl Fn(&Agent, &family::Device) -> bool) -> ByteBuf {
        let goes = |device: &Agent| self.family.devices.get(device).is_some_and(|d| gone(device, d));
        let family = self.family.weighty.iter().filter(|(a, _)| goes(a));
        let albums = self.albums.values().flat_map(|a| &a.contents.weighty).filter(|(seat, _)| self.family.seats.get(*seat).is_some_and(&goes));
        // The newest first, should it ever be too much.
        family::known(family.chain(albums).flat_map(|(_, said)| said.iter().rev()))
    }

    /// What was here before its author was removed, though whoever removed them did not know it.
    fn vouch_for(&self) -> BTreeMap<Agent, Vec<Hash>> {
        let mut all: BTreeMap<Agent, Vec<Hash>> = BTreeMap::new();
        let Some(since) = self.device().and_then(|d| self.family.devices.get(&d)).map(|d| d.since) else { return all };
        let mut look = |device: &Agent, hash: &Hash, at: Option<i64>| {
            let time = self.family.end_of(device);
            let mine = self.family.devices.get(device).is_none_or(|d| Some(d.person) == self.me());
            if !mine && at.zip(time).is_some_and(|(at, time)| at < time && since < time) {
                all.entry(*device).or_default().push(*hash);
            }
        };
        if !self.family.unheard.is_empty() {
            let arrived: HashMap<Hash, i64> = self.log.items.iter().map(|i| (i.item.hash, i.at)).collect();
            self.family.unheard.iter().for_each(|(device, hash)| look(device, hash, arrived.get(hash).copied()));
        }
        for open in self.albums.values() {
            for (seat, hash) in &open.contents.unheard {
                if let Some(device) = self.family.seats.get(seat) {
                    look(device, hash, open.arrived.get(hash).copied());
                }
            }
        }
        all
    }

    /// Helps to find out why a key is missing. Names nobody and shows no key.
    fn tell_about_key(&self) {
        let (Some(me), Some(place)) = (self.device(), &self.saved.family) else { return };
        let mut unread = 0;
        for i in &self.log.items {
            let Content::Fact(data) = &i.item.content else { continue };
            let Some(fact) = self.ring.open(&place.seed, &i.item.author, data).ok().and_then(|plain| decode(&plain).ok()) else {
                unread += 1;
                continue;
            };
            let (kind, keys) = match fact {
                family::Fact::Remove { keys, .. } => ("remove", keys),
                family::Fact::RemoveDevice { keys, .. } => ("device", keys),
                family::Fact::NewKey(keys) => ("new", keys),
                family::Fact::Rekey(keys) => ("handed on", keys),
                _ => continue,
            };
            let (here, current) = (self.ring.get(&keys.key).is_some(), keys.key == self.family.key);
            let (mine, own, known) = (keys.wrapped.iter().any(|(to, _)| *to == me), i.item.author == me, self.family.devices.get(&i.item.author).map(|d| d.removed.is_none()));
            tracing::warn!("key by {kind}: current {current}, here {here}, for me {mine}, by me {own}, author there {known:?}, for {} devices, {} s ago", keys.wrapped.len(), (now() - i.item.time) / 1_000_000);
        }
        tracing::warn!("the current key is missing: {} keys here, {unread} facts unreadable, founder {}, devices {}", self.ring.keys().len(), place.founder == me, self.family.devices.len());
    }

    fn replay_family(&mut self) {
        let (Some(place), Some(first)) = (&self.saved.family, self.ring.keys().first()) else { return };
        let items = self.log.items.iter().filter_map(|i| {
            let author = i.item.author;
            let said = match &i.item.content {
                Content::Fact(data) => Said::Fact(decode(&self.ring.open(&place.seed, &author, data).ok()?).ok()?),
                Content::Request(data) => {
                    let (invite, request) = open_request(&self.ring, &author, data).ok()?;
                    Said::Request { invite, request }
                }
                Content::Confirmation { member, own, data, .. } => Said::Confirmation { member: *member, own: *own, admission: decode(data).ok()? },
            };
            Some(family::Item { hash: i.item.hash, author, time: i.item.time, said })
        });
        self.family = Family::replay(place.founder, first.id(), items.collect(), now());
        self.read_own();
    }

    fn replay_album(&mut self, id: &AlbumId) {
        let (Some(open), Some(album)) = (self.albums.get(id), self.family.albums.get(id)) else { return };
        let mut arrived = HashMap::new();
        let mut items = Vec::new();
        for i in &open.log.items {
            let Content::Fact(data) = &i.item.content else { continue };
            let Some(fact) = self.ring.open(&album.network, &i.item.author, data).ok().and_then(|plain| decode(&plain).ok()) else { continue };
            arrived.insert(i.item.hash, i.at);
            items.push(album::Item { hash: i.item.hash, author: i.item.author, time: i.item.time, fact });
        }
        let contents = Contents::replay(&self.family, items);
        let open = self.albums.get_mut(id).expect("just read");
        open.contents = contents;
        open.arrived = arrived;
    }

    fn replay_albums(&mut self) {
        let ids: Vec<AlbumId> = self.albums.keys().copied().collect();
        ids.iter().for_each(|id| self.replay_album(id));
        self.let_go();
    }

    fn let_go(&mut self) {
        let there: BTreeMap<AlbumId, _> = self.albums.iter().map(|(id, a)| (*id, a.contents.arrived())).collect();
        for open in self.albums.values_mut() {
            open.contents.let_go(&there);
        }
    }

    /// Keys others wrapped for this device. True if there was a new one.
    fn collect_keys(&mut self, secret: &DeviceSecret) -> bool {
        let (Some(me), Some(place)) = (self.device(), self.saved.family.clone()) else { return false };
        let mut found = Vec::new();
        for i in &self.log.items {
            let Content::Fact(data) = &i.item.content else { continue };
            let fact = self.ring.open(&place.seed, &i.item.author, data).ok().and_then(|plain| decode(&plain).ok());
            let (Some(family::Fact::Remove { keys, .. } | family::Fact::RemoveDevice { keys, .. }) | Some(family::Fact::Rekey(keys) | family::Fact::NewKey(keys))) = fact else { continue };
            if self.ring.get(&keys.key).is_none() {
                found.extend(keys.wrapped.iter().filter(|(to, _)| *to == me).filter_map(|(_, wrapped)| family_key(&secret.unwrap(wrapped).ok()?)));
            }
        }
        let mut new = false;
        for key in found {
            self.saved.keys.push(*key.bytes());
            new |= self.ring.add(key);
        }
        new
    }
}

/// How long to wait until another device hands on a missing key.
const KEY_COMES: Duration = Duration::from_secs(20);

fn family_key(bytes: &[u8]) -> Option<FamilyKey> {
    bytes.try_into().ok().map(FamilyKey::from_bytes)
}

fn wrap_for<'a>(key: &FamilyKey, to: impl Iterator<Item = (&'a Agent, &'a DevicePublic)>) -> Result<Rekey> {
    let wrapped = to.map(|(agent, public)| Ok((*agent, ByteBuf::from(public.wrap(key.bytes()).map_err(fail)?)))).collect::<Result<_>>()?;
    Ok(Rekey { key: key.id(), wrapped })
}

fn album_app(id: &AlbumId, times: u32) -> String {
    format!("album-{}-{times}", hex(id))
}

impl Engine {
    /// Holochain for all families on this device. `key` guards everything secret.
    pub async fn conductor(dir: &Path, key: &[u8; 32], servers: &Servers) -> Result<Conductor> {
        let network = dir.join("holochain");
        std::fs::create_dir_all(&network).map_err(fail)?;
        Conductor::start(&network, hex(key).as_bytes(), servers).await
    }

    /// One family, or the place for one. `dir` belongs to it alone.
    pub async fn start(conductor: Conductor, dir: &Path, key: [u8; 32]) -> Result<Self> {
        let store = Store::new(dir, key)?;
        let mut saved = store.load()?;
        if saved.device.is_empty() {
            saved.device = DeviceSecret::generate().map_err(fail)?.to_bytes().to_vec();
            store.save(|| saved.clone())?;
        }
        let mut state = State { ring: KeyRing::new(saved.keys.iter().map(|k| FamilyKey::from_bytes(*k)).collect()), saved, ..State::default() };
        if let Some(place) = &state.saved.family {
            state.net = conductor.net(&place.app).await?;
            state.log = Log::new(store.items(&place.app));
        }
        for (id, place) in &state.saved.albums {
            let app = album_app(id, place.times);
            if place.joined {
                if let Some(net) = conductor.net(&app).await? {
                    let log = Log::new(store.items(&app));
                    state.albums.insert(*id, Open { net, app, log, contents: Contents::default(), arrived: HashMap::new() });
                }
            }
        }
        state.replay_family();
        state.replay_albums();
        Ok(Self { conductor, store, state: RwLock::new(state), working: Default::default(), partly: Default::default(), counted: Default::default(), turn: Default::default(), lines: Default::default(), told: Default::default(), held: Default::default(), pieces: Default::default() })
    }

    /// Looks at the current state. Never waits for the network.
    pub fn see<T>(&self, look: impl FnOnce(&State) -> T) -> T {
        look(&self.state.read().unwrap_or_else(|e| e.into_inner()))
    }

    fn change<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        change(&mut self.state.write().unwrap_or_else(|e| e.into_inner()))
    }

    fn save(&self) -> Result<()> {
        self.store.save(|| self.see(|s| s.saved.clone()))
    }

    fn secret(&self) -> Result<DeviceSecret> {
        DeviceSecret::from_bytes(&self.see(|s| s.saved.device.clone())).map_err(fail)
    }

    fn family_net(&self) -> Result<Net> {
        self.see(|s| s.net.clone()).ok_or_else(|| fail("not in a family"))
    }

    pub async fn online(&self) -> Result<()> {
        self.conductor.online().await
    }

    /// Stops all albums, for example on mobile data or when the phone is almost full.
    pub async fn hold(&self, hold: bool) -> Result<()> {
        let _working = self.working.lock().await;
        if self.held.swap(hold, Ordering::Relaxed) != hold {
            for net in self.see(|s| s.albums.values().map(|a| a.net.clone()).collect::<Vec<_>>()) {
                net.reach(!hold).await?;
            }
        }
        Ok(())
    }

    // ---- Coming in and going out ----

    pub async fn found(&self, name: &str, family: &str) -> Result<()> {
        let _working = self.working.lock().await;
        self.leave_family().await?;
        let key = FamilyKey::generate().map_err(fail)?;
        let me = self.conductor.new_agent().await?;
        let founder = crate::net::agent(&me);
        let place = Place { app: format!("family-{}", now()), seed: random().map_err(fail)?, founder };
        let net = self.conductor.join(&place.app, &place.seed, Some(&founder), Some(me)).await?;
        let fact = family::Fact::Founded { family: family.into(), name: name.into(), keys: self.secret()?.public() };
        let sealed = seal(&key, &place.seed, &net.agent, &encode(&fact)).map_err(fail)?;
        net.add_fact(&sealed, None).await?;
        self.change(|s| {
            s.saved.family = Some(place);
            s.saved.keys = vec![*key.bytes()];
            s.saved.seen = now();
            s.ring = KeyRing::new(vec![key]);
            s.net = Some(net);
        });
        self.save()?;
        self.refresh_family().await.map(|_| ())
    }

    /// Makes an invitation; the code goes into the QR code.
    pub async fn invite(&self, own: bool) -> Result<String> {
        self.ticket(own, false).await
    }

    /// For the device `to`, which this person has confirmed in another family.
    pub async fn offer(&self, to: [u8; 16]) -> Result<Offer> {
        Ok(Offer { to, code: self.ticket(true, true).await?, token: InviteSecret(random().map_err(fail)?) })
    }

    async fn ticket(&self, own: bool, quiet: bool) -> Result<String> {
        let id: [u8; 16] = random().map_err(fail)?;
        self.say(family::Fact::Invite { id, own, quiet }).await?;
        self.see(|s| {
            let place = s.saved.family.as_ref().ok_or_else(|| fail("not in a family"))?;
            let pictures = s.albums.values().flat_map(|a| a.contents.pictures.values());
            let me = s.me().and_then(|me| s.family.people.get(&me)).ok_or_else(|| fail("not in the family yet"))?;
            Ok(Ticket {
                network: place.seed,
                founder: place.founder,
                invite: id,
                secret: s.key()?.invitation(&id),
                own,
                pictures: pictures.clone().count() as u32,
                bytes: pictures.map(|p| p.picture.header.len).sum(),
                family: s.family.name.clone(),
                invited_by: me.name.clone(),
            }
            .code())
        })
    }

    pub async fn join(&self, ticket: &Ticket, name: &str) -> Result<()> {
        self.join_with(ticket, name, None).await
    }

    /// The token comes with an [`Offer`].
    pub async fn join_with(&self, ticket: &Ticket, name: &str, token: Option<InviteSecret>) -> Result<()> {
        let _working = self.working.lock().await;
        self.leave_family().await?;
        let place = Place { app: format!("family-{}", now()), seed: ticket.network, founder: ticket.founder };
        let net = self.conductor.join(&place.app, &place.seed, Some(&place.founder), None).await?;
        self.change(|s| {
            s.saved.family = Some(place);
            s.saved.waiting = Some(Waiting { family: ticket.family.clone(), name: name.into(), invite: ticket.invite, secret: ticket.secret.clone(), asked: false, own: ticket.own, since: now(), token });
            s.net = Some(net);
        });
        self.save()?;
        self.ask().await
    }

    /// Keeps the own picture on this device until the family may see it.
    /// When this person last chose a picture, and which. An empty one means none.
    pub fn own_face(&self) -> (i64, Vec<u8>) {
        self.see(|s| s.me().and_then(|me| s.family.people.get(&me)).map(|p| (p.faced, p.face.as_ref().map(|(_, f)| f.clone()).unwrap_or_default())).unwrap_or_default())
    }

    pub fn keep_face(&self, picture: Vec<u8>) -> Result<()> {
        self.change(|s| s.saved.face = Some(ByteBuf::from(picture)));
        self.save()
    }

    async fn ask(&self) -> Result<()> {
        let Some(waiting) = self.see(|s| s.saved.waiting.clone()).filter(|w| !w.asked) else { return Ok(()) };
        let net = self.family_net()?;
        let proof = waiting.token.as_ref().map_or(Ok(ByteBuf::new()), |t| own::proof(t, &net.agent)).map_err(fail)?;
        let request = Request { name: waiting.name, keys: self.secret()?.public(), proof };
        net.add_request(seal_request(&waiting.invite, &waiting.secret, &net.agent, &request).map_err(fail)?).await?;
        self.change(|s| s.saved.waiting.iter_mut().for_each(|w| w.asked = true));
        self.save()
    }

    /// Forgets the family on this device, with all pictures.
    pub async fn forget(&self) -> Result<()> {
        let _working = self.working.lock().await;
        self.leave_family().await
    }

    async fn leave_family(&self) -> Result<()> {
        let old = self.change(|s| {
            let device = std::mem::take(&mut s.saved.device);
            let old = std::mem::take(s);
            s.saved.device = device;
            old
        });
        self.save()?;
        for (id, place) in old.saved.albums {
            let app = album_app(&id, place.times);
            self.conductor.leave(&app).await?;
            self.store.forget_items(&app);
        }
        if let Some(place) = old.saved.family {
            self.conductor.leave(&place.app).await?;
            self.store.forget_items(&place.app);
        }
        Ok(())
    }

    // ---- Saying things ----

    pub async fn say(&self, fact: family::Fact) -> Result<Hash> {
        let _working = self.working.lock().await;
        let hash = self.say_only(&fact).await?;
        self.refresh_family().await?;
        Ok(hash)
    }

    async fn say_only(&self, fact: &family::Fact) -> Result<Hash> {
        if !self.see(State::inside) {
            return Err(fail("this device is not in the family"));
        }
        let key = self.see(|s| s.key().cloned())?;
        self.say_with(&key, fact).await
    }

    async fn say_with(&self, key: &FamilyKey, fact: &family::Fact) -> Result<Hash> {
        let net = self.family_net()?;
        let (sealed, proof) = self.see(|s| {
            let place = s.saved.family.as_ref().ok_or_else(|| fail("not in a family"))?;
            Ok::<_, crate::Failure>((seal(key, &place.seed, &net.agent, &encode(fact)).map_err(fail)?, s.proof()))
        })?;
        net.add_fact(&sealed, proof.as_ref()).await
    }

    pub async fn say_in(&self, album: &AlbumId, fact: album::Fact) -> Result<Hash> {
        let _working = self.working.lock().await;
        let hash = self.say_in_only(album, fact).await?;
        self.refresh_album(album).await?;
        Ok(hash)
    }

    async fn say_in_only(&self, album: &AlbumId, mut fact: album::Fact) -> Result<Hash> {
        // With it the others can tell whose it is, even after somebody has moved it.
        let words = self.see(|s| Some((s.albums.get(album)?.net.clone(), s.album(album)?.words(&fact)?)));
        if let (Some((net, words)), Some(signed)) = (words, fact.unsigned()) {
            *signed = Some(Signed { seat: net.agent, proof: net.sign(&words).await?.into() });
        }
        let (net, sealed) = self.see(|s| {
            let open = s.albums.get(album).ok_or_else(|| fail("the album is not on this device"))?;
            let seed = s.family.albums.get(album).ok_or_else(|| fail("no such album"))?.network;
            Ok::<_, crate::Failure>((open.net.clone(), seal(s.key()?, &seed, &open.net.agent, &encode(&fact)).map_err(fail)?))
        })?;
        net.add_fact(&sealed, None).await
    }

    // ---- The family ----

    pub async fn confirm(&self, request: &Hash) -> Result<()> {
        let _working = self.working.lock().await;
        let asking = self.see(|s| s.asking().find(|a| a.request == *request).cloned());
        self.let_in(&asking.ok_or_else(|| fail("nobody is asking any more"))?).await?;
        self.refresh_family().await.map(|_| ())
    }

    /// Devices this person has confirmed in another family come in without being asked about.
    pub async fn let_own_in(&self, offers: &[Offer]) -> Result<bool> {
        let _working = self.working.lock().await;
        let asking: Vec<Asking> = self.see(|s| {
            let me = s.me().filter(|_| s.inside());
            s.family.asking.iter().filter(|a| a.quiet && Some(a.invited_by) == me && offers.iter().any(|o| o.fits(a))).cloned().collect()
        });
        for asking in &asking {
            self.let_in(asking).await?;
        }
        if !asking.is_empty() {
            self.refresh_family().await?;
        }
        Ok(!asking.is_empty())
    }

    /// Tells the other devices of this person, unless they know it already.
    pub async fn tell_own(&self, own: Own) -> Result<bool> {
        let _working = self.working.lock().await;
        let sealed = self.see(|s| {
            let (Some(device), Some(me)) = (s.device().filter(|_| s.inside()), s.me()) else { return Ok(None) };
            let to: BTreeMap<&Agent, &DevicePublic> = s.family.devices_now().filter(|(_, d)| d.person == me).map(|(a, d)| (a, &d.keys)).collect();
            let told = s.own.get(&device) == Some(&own) && s.family.own.get(&device).is_some_and(|t| t.iter().map(|(a, _)| a).eq(to.keys().copied()));
            if to.len() < 2 || told { Ok(None) } else { own.seal(to.into_iter()).map(Some) }
        });
        let Some(to) = sealed.map_err(fail)? else { return Ok(false) };
        self.say_only(&family::Fact::Own { to }).await?;
        self.refresh_family().await
    }

    /// What is here now has been looked at.
    pub fn look(&self) -> Result<()> {
        self.change(State::look);
        self.save()
    }

    async fn let_in(&self, asking: &Asking) -> Result<()> {
        let net = self.family_net()?;
        let (keys, ids, proof, admin) = self.see(|s| {
            let all: Vec<u8> = s.ring.keys().iter().flat_map(|k| *k.bytes()).collect();
            (zeroize::Zeroizing::new(all), s.ring.ids(), s.proof(), s.me().is_some_and(|me| s.family.admin(&me)))
        });
        let admission = Admission { request: asking.request, keys: ids, wrapped: asking.keys.wrap(&keys).map_err(fail)? };
        net.add_confirmation(&asking.device, asking.own && admin, asking.own, encode(&admission), proof.as_ref()).await?;
        Ok(())
    }

    pub async fn set_admin(&self, person: PersonId, on: bool) -> Result<()> {
        let _working = self.working.lock().await;
        self.say_only(&family::Fact::Admin { person, on }).await?;
        if on {
            // The network lets nobody in without an admin's confirmation, so hand one out.
            let net = self.family_net()?;
            let (devices, proof) = self.see(|s| {
                let devices: Vec<Agent> = s.family.devices_now().filter(|(_, d)| d.person == person).map(|(a, _)| *a).collect();
                (devices, s.proof())
            });
            for device in devices {
                net.add_confirmation(&device, true, false, Vec::new(), proof.as_ref()).await?;
            }
        }
        self.refresh_family().await.map(|_| ())
    }

    pub async fn remove(&self, person: PersonId) -> Result<()> {
        let knew = self.see(|s| s.heard_of(|_, d| d.person == person));
        self.with_new_key(|d, _| d.person != person, |keys| family::Fact::Remove { person, keys, knew: Some(knew) }).await
    }

    pub async fn remove_device(&self, device: Agent) -> Result<()> {
        let knew = self.see(|s| s.heard_of(|a, _| *a == device));
        self.with_new_key(|_, a| *a != device, |keys| family::Fact::RemoveDevice { device, keys, knew: Some(knew) }).await
    }

    /// The person wants out. True if nothing keeps this device from forgetting the family at once.
    /// The head names who comes after.
    ///
    /// With further devices only this one goes. Nobody may lose the family on their phone because
    /// they took it off their computer.
    pub async fn leave(&self, heir: Option<PersonId>) -> Result<bool> {
        if self.see(|s| s.inside() && s.more_devices()) {
            self.change(|s| s.saved.leaving = Some(now()));
            self.save()?;
            return Ok(false);
        }
        if self.see(State::alone) {
            return Ok(true);
        }
        if self.see(|s| s.family.head() == s.me()) {
            self.crown(heir.ok_or_else(|| fail("somebody has to become head first"))?).await?;
        }
        self.change(|s| s.saved.leaving = Some(now()));
        self.save()?;
        Ok(false)
    }

    async fn crown(&self, heir: PersonId) -> Result<()> {
        if !self.see(|s| s.family.active(&heir) && Some(heir) != s.me()) {
            return Err(fail("somebody has to become head first"));
        }
        if !self.see(|s| s.family.admin(&heir)) {
            self.set_admin(heir, true).await?;
        }
        self.say(family::Fact::Head { person: heir }).await.map(|_| ())
    }

    /// The head ends the family for everybody. They get some time to save what they want to keep.
    pub async fn dissolve(&self) -> Result<()> {
        self.say(family::Fact::Dissolve { on: true }).await?;
        if self.see(|s| s.family.dissolved.is_none()) {
            return Err(fail("only the head can do that"));
        }
        self.change(|s| s.saved.leaving = Some(now()));
        self.save()
    }

    /// Changed their mind in time. False if the others know already.
    pub async fn stay(&self) -> Result<bool> {
        if !self.see(State::inside) {
            return Ok(false);
        }
        if self.see(|s| s.family.dissolved.is_some() && s.family.head() == s.me()) {
            self.say(family::Fact::Dissolve { on: false }).await?;
        }
        self.change(|s| {
            s.saved.leaving = None;
            s.saved.hurry = false;
        });
        self.save()?;
        Ok(true)
    }

    /// Takes an ending family off this device before its time. False if the others have to hear of it first.
    pub fn hurry(&self) -> Result<bool> {
        if self.see(|s| s.saved.leaving.is_none() || s.family.dissolved.is_none() || s.alone()) {
            return Ok(true);
        }
        self.change(|s| s.saved.hurry = true);
        self.save()?;
        Ok(false)
    }

    /// Goes on with leaving or ending. True once the family can be forgotten here.
    pub async fn part(&self) -> Result<bool> {
        let Some(me) = self.see(State::me) else { return Ok(false) };
        let ends = self.see(|s| s.family.dissolved.is_some());
        if ends != self.see(|s| s.saved.ends_since.is_some()) {
            self.change(|s| s.saved.ends_since = ends.then(now));
            self.save()?;
        }
        let heard = |s: &mut State| s.left.get_or_insert_with(Instant::now).elapsed() > GOODBYE && (s.company || !s.around.is_empty());
        if ends {
            return Ok(self.change(|s| s.saved.ends_since.is_some_and(|t| t + family::BIN < now()) || s.saved.hurry && heard(s)));
        }
        let Some(since) = self.see(|s| s.saved.leaving) else { return Ok(false) };
        let late = since + GIVE_UP < now();
        if self.see(State::inside) {
            if !late && self.see(|s| s.only_here()) > 0 {
                return Ok(false);
            }
            if let Some(device) = self.see(|s| s.device().filter(|_| s.more_devices())) {
                self.remove_device(device).await?;
            } else if self.see(State::alone) {
                return Ok(true);
            } else {
                // The other devices went meanwhile, and nobody was asked who comes after.
                if let Some(heir) = self.see(|s| s.family.head().filter(|h| *h == me).and_then(|_| s.family.next_head())) {
                    self.crown(heir).await?;
                }
                self.remove(me).await?;
            }
            return Ok(false);
        }
        Ok(self.change(|s| late || !s.family.active(&me) && !s.family.left(&me) || heard(s)))
    }

    async fn with_new_key(&self, stays: impl Fn(&family::Device, &Agent) -> bool, fact: impl FnOnce(Rekey) -> family::Fact) -> Result<()> {
        let _working = self.working.lock().await;
        let key = FamilyKey::generate().map_err(fail)?;
        let keys = self.see(|s| wrap_for(&key, s.family.devices_now().filter(|(a, d)| stays(d, a)).map(|(a, d)| (a, &d.keys))))?;
        self.say_only(&fact(keys)).await?;
        self.refresh_family().await.map(|_| ())
    }

    // ---- Albums ----

    pub async fn new_album(&self, title: &str, year: Option<i32>) -> Result<AlbumId> {
        let _working = self.working.lock().await;
        let id: AlbumId = random().map_err(fail)?;
        self.say_only(&family::Fact::Album { id, network: random().map_err(fail)?, title: title.into(), year }).await?;
        self.refresh_family().await?;
        self.enter_albums().await?;
        Ok(id)
    }

    /// Pictures without an album lie in one network per year.
    pub async fn year(&self, year: i32) -> Result<AlbumId> {
        let there = self.see(|s| s.family.albums.values().filter(|a| a.year == Some(year)).min_by_key(|a| (a.since, a.id)).map(|a| a.id));
        match there {
            Some(id) => Ok(id),
            None => self.new_album("", Some(year)).await,
        }
    }

    /// Joins what is new and leaves what is gone.
    async fn enter_albums(&self) -> Result<bool> {
        let (enter, gone) = self.see(|s| {
            let member = s.me().is_some_and(|me| s.family.active(&me));
            let enter: Vec<(AlbumId, [u8; 32])> = s
                .family
                .albums
                .values()
                .filter(|a| member && s.saved.albums.get(&a.id).is_none_or(|p| p.dropped.is_none() && !(p.joined && p.signed)))
                .map(|a| (a.id, a.network))
                .collect();
            let known = !s.family.people.is_empty();
            let gone: Vec<AlbumId> = s.saved.albums.keys().filter(|id| known && !s.family.albums.contains_key(*id)).copied().collect();
            (enter, gone)
        });
        let changed = !enter.is_empty() || !gone.is_empty();
        for (id, seed) in enter {
            let place = self.change(|s| s.saved.albums.entry(id).or_default().clone());
            let app = album_app(&id, place.times);
            let net = match self.conductor.net(&app).await? {
                Some(net) => net,
                None => timed("joining an album", self.conductor.join(&app, &seed, None, None)).await?,
            };
            let agent = net.agent;
            let device = self.see(State::device).ok_or_else(|| fail("not in a family"))?;
            let proof = net.sign(&seat_words(&id, &device)).await?.into();
            let seat = family::Fact::Seat { album: id, agent, proof };
            self.change(|s| {
                s.albums.entry(id).or_insert_with(|| Open { net, app, log: Log::default(), contents: Contents::default(), arrived: HashMap::new() });
                s.saved.albums.entry(id).or_default().joined = true;
            });
            self.save()?;
            timed("saying so", self.say_only(&seat)).await?;
            self.change(|s| s.saved.albums.entry(id).or_default().signed = true);
            self.save()?;
        }
        for id in gone {
            self.let_album_go(&id, None).await?;
        }
        if changed {
            self.refresh_family().await?;
        }
        Ok(changed)
    }

    async fn let_album_go(&self, id: &AlbumId, dropped: Option<Dropped>) -> Result<()> {
        let app = self.change(|s| {
            let app = album_app(id, s.saved.albums.get(id).map_or(0, |p| p.times));
            if let Some(open) = s.albums.remove(id) {
                open.contents.pictures.keys().for_each(|p| {
                    s.saved.complete.remove(p);
                });
            }
            match dropped {
                Some(dropped) => {
                    let place = s.saved.albums.entry(*id).or_default();
                    *place = AlbumPlace { times: place.times + 1, dropped: Some(dropped), ..AlbumPlace::default() };
                }
                None => {
                    s.saved.albums.remove(id);
                }
            }
            app
        });
        // First the note, then the data: an interruption leaves too much rather than too little.
        self.save()?;
        self.conductor.leave(&app).await?;
        self.store.forget_items(&app);
        Ok(())
    }

    /// Off this phone, as soon as another device promises to keep it.
    pub async fn drop_album(&self, id: AlbumId) -> Result<()> {
        self.change(|s| s.saved.albums.entry(id).or_default().dropping = true);
        self.save()?;
        self.say(family::Fact::MayDrop { album: id }).await.map(|_| ())
    }

    /// Back onto this phone.
    pub async fn fetch_album(&self, id: AlbumId) -> Result<()> {
        let _working = self.working.lock().await;
        self.change(|s| {
            s.saved.albums.entry(id).and_modify(|p| p.dropped = None);
        });
        self.save()?;
        self.enter_albums().await.map(|_| ())
    }

    // ---- Pictures ----

    /// Puts a file in, unchanged. `None` if the album has it already.
    pub async fn add(&self, album: AlbumId, mut file: impl Read + Seek + Send, new: New) -> Result<Option<Hash>> {
        let mut buffer = vec![0; PIECE_LEN];
        let mut len = 0;
        let mut pieces = Vec::new();
        let mut sha = family_album_core::original::Checksum::default();
        loop {
            let n = fill(&mut file, &mut buffer)?;
            sha.update(&buffer[..n]);
            len += n as u64;
            if n < PIECE_LEN {
                break;
            }
        }
        let checksum = sha.finish();
        if self.see(|s| s.album(&album).is_some_and(|c| c.holds(&checksum))) {
            return Ok(None);
        }
        file.rewind().map_err(fail)?;
        let key = self.see(|s| s.key().cloned())?;
        let net = self.see(|s| s.albums.get(&album).map(|a| a.net.clone())).ok_or_else(|| fail("the album is not on this device"))?;
        let header = Header::new(len).map_err(fail)?;
        let cipher = PieceCipher::new(&key, header.clone());
        for index in 0..header.pieces {
            let n = fill(&mut file, &mut buffer)?;
            pieces.push(net.add_piece(&cipher.seal(index, &buffer[..n]).map_err(fail)?, None).await?);
        }
        let small = Header::new(new.preview.len() as u64).map_err(fail)?;
        let sealed = PieceCipher::new(&key, small.clone()).seal(0, &new.preview).map_err(fail)?;
        let preview = (small, net.add_piece(&sealed, None).await?);
        let New { taken, width, height, video_seconds, mime, .. } = new;
        let picture = Picture { key: key.id(), header, checksum, pieces, preview, taken, width, height, video_seconds, mime, origin: None, signed: None };
        let hash = self.say_in(&album, album::Fact::Picture(picture.into())).await?;
        self.change(|s| s.saved.complete.insert(hash));
        self.save()?;
        Ok(Some(hash))
    }

    /// Puts a picture into another album, with its comments. Everybody hides the old one only
    /// when the new one has reached them.
    pub async fn move_to(&self, from: AlbumId, picture: Hash, to: AlbumId) -> Result<()> {
        let missing = || fail("the picture is not completely here");
        let (shown, comments, reactions, old, new) = self.see(|s| {
            let comments: Vec<_> = s.album(&from)?.comments.iter().filter(|c| c.picture == picture).cloned().collect();
            Some((s.picture(&from, &picture)?.clone(), comments, s.album(&from)?.reactions.clone(), s.albums.get(&from)?.net.clone(), s.albums.get(&to)?.net.clone()))
        }).ok_or_else(missing)?;
        let checksum = shown.picture.checksum;
        if !self.see(|s| s.album(&to).is_some_and(|c| c.holds(&checksum))) {
            // Same key and header, so the encrypted pieces can be handed on as they are.
            let mut copy = shown.picture.clone();
            for piece in &mut copy.pieces {
                *piece = new.add_piece(&old.piece(piece).await?.ok_or_else(missing)?, None).await?;
            }
            copy.preview.1 = new.add_piece(&old.piece(&copy.preview.1).await?.ok_or_else(missing)?, None).await?;
            copy.origin = Some((shown.by, shown.since));
            let hash = self.say_in(&to, album::Fact::Picture(copy.into())).await?;
            let mut now_called = HashMap::from([(picture, hash)]);
            for c in comments {
                let answers = c.answers.and_then(|a| now_called.get(&a).copied());
                let copy = self.say_in(&to, album::Fact::Comment { picture: hash, text: c.text, origin: Some((c.by, c.time)), answers, signed: c.signed }).await?;
                now_called.insert(c.hash, copy);
            }
            for (old, new) in now_called {
                for (by, r) in reactions.get(&old).into_iter().flatten().filter(|(_, r)| r.signed.is_some()) {
                    self.say_in(&to, album::Fact::React { to: new, emoji: r.emoji.clone(), origin: Some(*by), signed: r.signed.clone() }).await?;
                }
            }
            self.change(|s| s.saved.complete.insert(hash));
        }
        self.say_in(&from, album::Fact::Moved { picture, to, checksum }).await?;
        self.change(State::let_go);
        self.save()
    }

    fn cipher(&self, key: &KeyId, header: &Header) -> Result<PieceCipher> {
        self.see(|s| s.ring.get(key).map(|k| PieceCipher::new(k, header.clone()))).ok_or_else(|| fail("the key has not arrived yet"))
    }

    pub async fn preview(&self, album: AlbumId, picture: Hash) -> Result<Option<Vec<u8>>> {
        let Some((net, key, (header, hash))) = self.see(|s| {
            let p = &s.picture(&album, &picture)?.picture;
            Some((s.albums.get(&album)?.net.clone(), p.key, p.preview.clone()))
        }) else { return Ok(None) };
        let Some(sealed) = net.piece(&hash).await? else { return Ok(None) };
        self.cipher(&key, &header)?.open(0, &sealed).map(Some).map_err(fail)
    }

    /// Pieces here and pieces in all.
    pub async fn progress(&self, album: AlbumId, picture: Hash) -> Result<(u32, u32)> {
        let Some((net, pieces, complete)) = self.see(|s| {
            let p = s.picture(&album, &picture)?;
            Some((s.albums.get(&album)?.net.clone(), p.picture.pieces.clone(), s.saved.complete.contains(&picture)))
        }) else { return Err(fail("no such picture")) };
        let all = pieces.len();
        if complete {
            return Ok((all as u32, all as u32));
        }
        let mut here = self.partly.lock().unwrap().get(&picture).copied().unwrap_or(0);
        while here < all && net.piece(&pieces[here]).await?.is_some() {
            here += 1;
        }
        if here == all {
            self.partly.lock().unwrap().remove(&picture);
            self.change(|s| s.saved.complete.insert(picture));
            self.save()?;
        } else {
            self.partly.lock().unwrap().insert(picture, here);
        }
        Ok((here as u32, all as u32))
    }

    /// A part of the original. Videos are played this way and never lie on disk in the clear.
    pub async fn read(&self, album: AlbumId, picture: Hash, offset: u64, len: u32) -> Result<Vec<u8>> {
        let (net, p) = self
            .see(|s| Some((s.albums.get(&album)?.net.clone(), s.picture(&album, &picture)?.picture.clone())))
            .ok_or_else(|| fail("no such picture"))?;
        let end = offset.saturating_add(len.into()).min(p.header.len);
        let mut out = Vec::with_capacity(end.saturating_sub(offset) as usize);
        let mut at = offset;
        while at < end {
            let index = (at / PIECE_LEN as u64) as u32;
            let kept = self.pieces.lock().unwrap().iter().find(|(k, _)| *k == (picture, index)).map(|(_, d)| d.clone());
            let piece = match kept {
                Some(piece) => piece,
                None => {
                    let sealed = net.piece(&p.pieces[index as usize]).await?.ok_or_else(|| fail("not completely here yet"))?;
                    let piece = std::sync::Arc::new(self.cipher(&p.key, &p.header)?.open(index, &sealed).map_err(fail)?);
                    let mut kept = self.pieces.lock().unwrap();
                    if kept.len() >= 4 {
                        kept.remove(0);
                    }
                    kept.push(((picture, index), piece.clone()));
                    piece
                }
            };
            let from = (at - u64::from(index) * PIECE_LEN as u64) as usize;
            let to = piece.len().min(from + (end - at) as usize);
            out.extend_from_slice(&piece[from..to]);
            at += (to - from) as u64;
        }
        Ok(out)
    }

    // ---- Noticing what others said ----

    /// One round. True if there is something new to show.
    pub async fn tick(&self) -> Result<bool> {
        let _working = self.working.lock().await;
        if self.see(|s| s.net.is_none()) {
            return Ok(false);
        }
        timed("reconnect", self.conductor.reconnect()).await?;
        timed("ask", self.ask()).await?;
        let mut changed = timed("refresh_family", self.refresh_family()).await?;
        if self.see(|s| s.saved.waiting.is_some()) {
            return Ok(changed);
        }
        // Nobody listens to a device that is out. What it has stays readable.
        let inside = self.see(State::inside);
        if inside {
            changed |= timed("do_duties", self.do_duties()).await?;
        }
        if inside && !self.held.load(Ordering::Relaxed) {
            changed |= timed("enter_albums", self.enter_albums()).await?;
        }
        for id in self.see(|s| s.albums.keys().copied().collect::<Vec<_>>()) {
            changed |= timed("refresh_album", self.refresh_album(&id)).await?;
        }
        if inside {
            changed |= timed("count_complete", self.count_complete()).await?;
        }
        changed |= timed("look_around", self.look_around()).await?;
        Ok(changed)
    }

    /// Finds out who is in touch. Nobody is told anything for this.
    async fn look_around(&self) -> Result<bool> {
        let Some(net) = self.see(|s| s.net.clone()) else { return Ok(false) };
        let (traffic, others) = (self.conductor.traffic().await?, net.others().await?);
        let mut lines = self.lines.lock().unwrap();
        lines.retain(|device, _| traffic.contains_key(device));
        let now = Instant::now();
        for (device, (got, all)) in traffic {
            let line = lines.entry(device).or_insert(Line { got, all, looked: now, heard: None, flowed: None });
            if got > line.got {
                line.heard = Some(now);
            }
            if all.saturating_sub(line.all) as f64 > FLOW * (now - line.looked).as_secs_f64().max(1.0) {
                line.flowed = Some(now);
            }
            (line.got, line.all, line.looked) = (got, all, now);
        }
        let lately = |then: Option<Instant>, limit| then.is_some_and(|t| now - t < limit);
        Ok(self.change(|s| {
            let me = s.me();
            let mut around = BTreeMap::new();
            for (device, agent) in &others {
                let Some(line) = lines.get(device).filter(|l| lately(l.heard, SILENT)) else { continue };
                let Some(d) = s.family.devices.get(agent).filter(|d| d.removed.is_none() && Some(d.person) != me && s.family.active(&d.person)) else { continue };
                *around.entry(d.person).or_default() |= lately(line.flowed, Duration::from_secs(4));
            }
            s.company = others.iter().any(|(device, agent)| {
                let mine = s.family.devices.get(agent).is_some_and(|d| d.removed.is_none() && Some(d.person) == me) && Some(*agent) != s.device();
                mine && lines.get(device).is_some_and(|l| lately(l.heard, SILENT))
            });
            let changed = around != s.around;
            s.around = around;
            changed
        }))
    }

    async fn fetch(&self, net: &Net, app: &str, known: impl Fn(&State) -> Option<&HashSet<Hash>>) -> Result<Vec<Arrived>> {
        let all = net.list().await?;
        let new: Vec<Hash> = self.see(|s| {
            let known = known(s);
            all.into_iter().filter(|h| known.is_none_or(|k| !k.contains(h))).collect()
        });
        let mut arrived = Vec::new();
        for some in new.chunks(50) {
            arrived.extend(net.read(some).await?.into_iter().map(|item| Arrived { item, at: now() }));
        }
        if !arrived.is_empty() {
            self.store.add_items(app, &arrived)?;
        }
        Ok(arrived)
    }

    async fn refresh_family(&self) -> Result<bool> {
        let Some((net, app)) = self.see(|s| Some((s.net.clone()?, s.saved.family.as_ref()?.app.clone()))) else { return Ok(false) };
        let arrived = self.fetch(&net, &app, |s| Some(&s.log.known)).await?;
        let new = !arrived.is_empty();
        let secret = self.secret()?;
        let keys = self.change(|s| {
            s.log.known.extend(arrived.iter().map(|a| a.item.hash));
            s.log.items.extend(arrived);
            let mut keys = s.saved.waiting.is_some() && admitted(s, &net.agent, &secret);
            // A new key may make another one readable.
            while s.collect_keys(&secret) {
                keys = true;
            }
            if new || keys {
                s.replay_family();
                s.replay_albums();
            }
            keys
        });
        if keys {
            self.save()?;
        }
        Ok(new || keys)
    }

    async fn refresh_album(&self, id: &AlbumId) -> Result<bool> {
        let Some((net, app)) = self.see(|s| s.albums.get(id).map(|a| (a.net.clone(), a.app.clone()))) else { return Ok(false) };
        let arrived = self.fetch(&net, &app, |s| s.albums.get(id).map(|a| &a.log.known)).await?;
        if arrived.is_empty() {
            return Ok(false);
        }
        self.change(|s| {
            if let Some(open) = s.albums.get_mut(id) {
                open.log.known.extend(arrived.iter().map(|a| a.item.hash));
                open.log.items.extend(arrived);
            }
            s.replay_album(id);
            s.let_go();
        });
        Ok(true)
    }

    /// Without the current key a device can say nothing. Usually another one hands it on within
    /// seconds; if nobody does, this one makes a new key for all.
    async fn find_key(&self) -> Result<bool> {
        let missing = self.see(|s| s.key().is_err());
        let (since, done) = self.change(|s| {
            if !missing {
                s.lost = None;
            } else if s.lost.is_none() {
                s.tell_about_key();
            }
            missing.then(|| *s.lost.get_or_insert((Instant::now(), false)))
        }).unwrap_or((Instant::now(), true));
        if done || since.elapsed() < KEY_COMES {
            return Ok(false);
        }
        self.change(|s| s.lost = Some((since, true)));
        let Some(old) = self.see(|s| s.ring.keys().last().cloned()) else { return Ok(false) };
        let key = FamilyKey::generate().map_err(fail)?;
        let keys = self.see(|s| wrap_for(&key, s.family.devices_now().map(|(a, d)| (a, &d.keys))))?;
        self.say_with(&old, &family::Fact::NewKey(keys)).await?;
        Ok(true)
    }

    /// What devices do for each other without asking anybody. Letting somebody in is never among it.
    async fn do_duties(&self) -> Result<bool> {
        let mut did = self.find_key().await?;
        let lacking = self.see(|s| {
            let mut by_key: BTreeMap<KeyId, Vec<(Agent, DevicePublic)>> = BTreeMap::new();
            for (agent, key) in s.family.lacking() {
                if s.ring.get(&key).is_some() && Some(agent) != s.device() {
                    by_key.entry(key).or_default().push((agent, s.family.devices[&agent].keys.clone()));
                }
            }
            by_key.into_iter().map(|(key, to)| wrap_for(s.ring.get(&key).expect("checked"), to.iter().map(|(a, k)| (a, k)))).collect::<Result<Vec<_>>>()
        })?;
        for keys in lacking {
            self.say_only(&family::Fact::Rekey(keys)).await?;
            did = true;
        }
        let face = self.see(|s| s.saved.face.clone().filter(|_| s.me().is_some_and(|me| s.family.active(&me))));
        if let Some(face) = face {
            self.say_only(&family::Fact::Face { picture: face.into_vec() }).await?;
            self.change(|s| s.saved.face = None);
            self.save()?;
            did = true;
        }
        // Whoever left made the key for the others, so they know it.
        if self.see(|s| s.family.needs_new_key() && s.me().is_some_and(|me| s.family.active(&me))) {
            let key = FamilyKey::generate().map_err(fail)?;
            let keys = self.see(|s| wrap_for(&key, s.family.devices_now().map(|(a, d)| (a, &d.keys))))?;
            self.say_only(&family::Fact::NewKey(keys)).await?;
            did = true;
        }
        for (device, items) in self.see(State::vouch_for) {
            self.say_only(&family::Fact::Knew { device, items: family::known(&items) }).await?;
            did = true;
        }
        let promises = self.see(|s| {
            let me = s.device();
            let full = |a: &family::Album| me.is_some_and(|me| a.has.get(&me).is_some_and(|n| Some(*n as usize) == s.album(&a.id).map(|c| c.pictures.len())));
            let wanted = s.family.albums.values().filter(|a| full(a) && me.is_some_and(|me| !a.drops.contains_key(&me)));
            wanted
                .flat_map(|a| a.drops.iter().filter(|(_, (_, keepers))| keepers.is_empty()).map(|(to, _)| family::Fact::Keep { album: a.id, to: *to }))
                .collect::<Vec<_>>()
        });
        for promise in promises {
            self.say_only(&promise).await?;
            did = true;
        }
        let free: Vec<AlbumId> = self.see(|s| {
            let Some(me) = s.device() else { return vec![] };
            let dropping = s.saved.albums.iter().filter(|(_, p)| p.dropping && p.joined).map(|(id, _)| *id);
            dropping.filter(|id| s.family.albums.get(id).and_then(|a| a.drops.get(&me)).is_some_and(|(_, keepers)| !keepers.is_empty())).collect()
        });
        for id in free {
            let summary = self.summary(&id).await?;
            self.let_album_go(&id, Some(summary)).await?;
            did = true;
        }
        if did {
            self.refresh_family().await?;
        }
        Ok(did)
    }

    async fn summary(&self, id: &AlbumId) -> Result<Dropped> {
        let (mut dropped, cover) = self.see(|s| {
            let contents = s.album(id).cloned().unwrap_or_default();
            let day = |p: &Shown| p.picture.taken.div_euclid(86_400) as i32;
            let dropped = Dropped {
                first: contents.pictures.values().map(day).min().unwrap_or(0),
                last: contents.pictures.values().map(day).max().unwrap_or(0),
                pictures: contents.pictures.len() as u32,
                bytes: contents.pictures.values().map(|p| p.picture.header.len).sum(),
                cover: Vec::new(),
            };
            (dropped, contents.cover.or_else(|| contents.pictures.keys().next().copied()))
        });
        if let Some(cover) = cover {
            dropped.cover = self.preview(*id, cover).await?.unwrap_or_default();
        }
        Ok(dropped)
    }

    /// Looks for a while which originals have become complete, and tells the family once an
    /// album is all here.
    async fn count_complete(&self) -> Result<bool> {
        let started = Instant::now();
        // Looking costs a question for every picture, so only if something worth it has come. Now
        // and then anyway, because what has come is sorted in a little later.
        let received: u64 = self.conductor.traffic().await?.values().map(|(got, _)| got).sum();
        let worth = self.counted.lock().unwrap().is_none_or(|(then, by_then)| then.elapsed() > LOOK_ANYWAY || received.abs_diff(by_then) > A_PIECE);
        let missing: Vec<(AlbumId, Hash)> = self.see(|s| {
            let all = s.albums.iter().flat_map(|(id, a)| a.contents.pictures.iter().map(move |(h, p)| (p.picture.taken, *id, *h)));
            let mut missing: Vec<_> = all.filter(|(_, _, h)| !s.saved.complete.contains(h)).collect();
            missing.sort_unstable_by(|a, b| b.cmp(a));
            if !missing.is_empty() {
                let from = self.turn.load(Ordering::Relaxed) % missing.len();
                missing.rotate_left(from);
            }
            missing.into_iter().map(|(_, a, h)| (a, h)).collect()
        });
        let mut changed = false;
        let mut to_the_end = worth;
        let mut looked = 0;
        for (album, picture) in missing.into_iter().filter(|_| worth) {
            if started.elapsed() > Duration::from_millis(700) {
                to_the_end = false;
                self.turn.fetch_add(looked, Ordering::Relaxed);
                break;
            }
            looked += 1;
            let (here, all) = self.progress(album, picture).await?;
            changed |= here == all;
        }
        if to_the_end {
            self.turn.store(0, Ordering::Relaxed);
            *self.counted.lock().unwrap() = Some((started, received));
        }
        let full: Vec<(AlbumId, u32)> = self.see(|s| {
            let Some(me) = s.device() else { return vec![] };
            let here = s.albums.iter().filter(|(_, a)| !a.contents.pictures.is_empty() && a.contents.pictures.keys().all(|p| s.saved.complete.contains(p)));
            here.map(|(id, a)| (*id, a.contents.pictures.len() as u32))
                .filter(|(id, n)| s.family.albums.get(id).is_some_and(|a| a.has.get(&me) != Some(n)) && !s.saved.albums.get(id).is_some_and(|p| p.dropping))
                .collect()
        });
        changed |= self.tell_got(!changed).await?;
        for (album, pictures) in full {
            self.say_only(&family::Fact::Has { album, pictures }).await?;
            changed = true;
        }
        if changed {
            self.refresh_family().await?;
        }
        Ok(changed)
    }

    /// Tells in each album which originals got here, many at once so that it costs little.
    async fn tell_got(&self, quiet: bool) -> Result<bool> {
        let news: Vec<(AlbumId, Vec<Hash>)> = self.see(|s| {
            // Somebody removed, or a device the newest key has not reached yet, has nothing to say.
            let Some(me) = s.me().filter(|me| s.family.active(me) && s.key().is_ok()) else { return vec![] };
            let open = s.albums.iter().filter(|(id, _)| !s.saved.albums.get(*id).is_some_and(|p| p.dropping));
            let new = |a: &Open| -> Vec<Hash> {
                let here = a.contents.pictures.keys().filter(|p| s.saved.complete.contains(*p));
                here.filter(|p| !a.contents.got.get(*p).is_some_and(|who| who.contains(&me))).copied().take(500).collect()
            };
            open.map(|(id, a)| (*id, new(a))).filter(|(_, new)| !new.is_empty()).collect()
        });
        let count: usize = news.iter().map(|(_, new)| new.len()).sum();
        let lately = self.told.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(5));
        if count == 0 || count < 50 && (lately || !quiet) {
            return Ok(false);
        }
        for (album, pictures) in news {
            self.say_in_only(&album, album::Fact::Got { pictures }).await?;
            self.refresh_album(&album).await?;
        }
        *self.told.lock().unwrap() = Some(Instant::now());
        Ok(true)
    }

    /// Notes something about this device alone.
    pub fn note(&self, note: impl FnOnce(&mut Saved)) -> Result<()> {
        self.change(|s| note(&mut s.saved));
        self.save()
    }
}

/// Looks for the confirmation of this device and takes the keys out of it.
fn admitted(s: &mut State, me: &Agent, secret: &DeviceSecret) -> bool {
    let keys = s.log.items.iter().find_map(|i| {
        let Content::Confirmation { member, data, .. } = &i.item.content else { return None };
        let admission: Admission = decode(data).ok().filter(|_| member == me)?;
        let keys = zeroize::Zeroizing::new(secret.unwrap(&admission.wrapped).ok()?);
        keys.chunks(32).map(family_key).collect::<Option<Vec<_>>>().filter(|k| !k.is_empty())
    });
    let Some(keys) = keys else { return false };
    s.saved.keys = keys.iter().map(|k| *k.bytes()).collect();
    s.saved.waiting = None;
    s.saved.seen = now();
    s.ring = KeyRing::new(keys);
    true
}

fn fill(file: &mut impl Read, buffer: &mut [u8]) -> Result<usize> {
    let mut n = 0;
    while n < buffer.len() {
        match file.read(&mut buffer[n..]) {
            Ok(0) => break,
            Ok(more) => n += more,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(fail(e)),
        }
    }
    Ok(n)
}
