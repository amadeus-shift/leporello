//! What the Android app calls. Everything is blocking and meant for a background thread; only
//! [`Album::view`] and the free functions return at once.
#[cfg(feature = "codes")]
pub mod code;
#[cfg(target_os = "android")]
mod android;
pub mod engine;
pub mod net;
pub mod store;

use engine::{now, Engine, State};
use family_album_core::album::{self, Shown};
use family_album_core::family::{self, Asking, News, Role, DAY};
use family_album_core::own::{Offer, Own};
use family_album_core::ticket::Ticket;
use family_album_core::timeline::{timeline, Block, Photo};
use family_album_core::{AlbumId, Hash};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::os::fd::FromRawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;

uniffi::setup_scaffolding!();

pub type Result<T> = std::result::Result<T, Failure>;

/// Something in the machinery failed. The app shows no details, they go to the log.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum Failure {
    #[error("{0}")]
    Internal(String),
}

pub(crate) fn fail(error: impl std::fmt::Display) -> Failure {
    Failure::Internal(error.to_string())
}

/// Short form of the long ids inside, handy for lists in the app.
fn id(long: &[u8]) -> i64 {
    i64::from_be_bytes(long[..8].try_into().expect("ids are longer")) & i64::MAX
}

#[derive(uniffi::Enum)]
pub enum Where {
    Outside,
    /// Spent: somebody else came in with this invitation, so nobody will ever see the request.
    Waiting { family: String, name: String, spent: bool, own: bool },
    Inside,
    /// Somebody removed this person or device. What is here stays readable.
    Removed,
}

#[derive(uniffi::Enum, Clone, Copy)]
pub enum RoleView {
    Head,
    Admin,
    Member,
}

#[derive(uniffi::Record)]
pub struct PersonView {
    pub id: i64,
    pub name: String,
    pub invited_by: Option<String>,
    pub role: RoleView,
    /// Pictures that have not reached this person yet, as far as known.
    pub missing: u32,
    pub days_away: u32,
    /// In touch with this device right now.
    pub online: bool,
    /// Pictures are flowing to or fro.
    pub busy: bool,
    /// Changes with every new picture of the person, see [`Album::face`].
    pub face: Option<i64>,
}

#[derive(uniffi::Record)]
pub struct AskingView {
    pub id: i64,
    pub name: String,
    pub invited_by: String,
    /// A further device of this person; the name is that of the device.
    pub own: bool,
}

#[derive(uniffi::Record)]
pub struct DeviceView {
    pub id: i64,
    pub this: bool,
    /// Milliseconds since 1970.
    pub since: i64,
}

#[derive(uniffi::Record)]
pub struct PictureView {
    pub id: i64,
    /// Seconds since 1970 as shown by a clock where it was taken.
    pub taken: i64,
    pub by: String,
    pub may_delete: bool,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
    pub video_seconds: Option<u32>,
    pub mime: String,
    pub comments: u32,
    pub new: bool,
    /// The last thing somebody else said about it since the person looked at what is new.
    pub said: Option<SaidView>,
}

#[derive(uniffi::Record)]
pub struct SaidView {
    pub by: String,
    pub text: String,
}

/// What one person deleted in one go.
#[derive(uniffi::Record)]
pub struct BinView {
    pub pictures: Vec<PictureView>,
    /// Milliseconds since 1970.
    pub deleted: i64,
}

#[derive(uniffi::Record)]
pub struct BlockView {
    /// None for single days.
    pub album: Option<i64>,
    /// Newest day last, within a day in the order they were taken.
    pub pictures: Vec<PictureView>,
}

#[derive(uniffi::Enum)]
pub enum Whereabouts {
    Here,
    /// Asked the others to keep it, no answer yet.
    Leaving,
    /// Not on this phone.
    Away { first: i32, last: i32, pictures: u32, bytes: u64, cover: Vec<u8> },
}

#[derive(uniffi::Record)]
pub struct TextView {
    pub day: Option<i32>,
    pub text: String,
    pub by: String,
    /// Set if somebody else changed this person's text and they have not looked at it.
    pub before: Option<String>,
}

#[derive(uniffi::Record)]
pub struct AlbumView {
    pub id: i64,
    pub title: String,
    /// Holds the pictures of a year that belong to no album.
    pub year: Option<i32>,
    pub cover: Option<i64>,
    pub texts: Vec<TextView>,
    pub place: Whereabouts,
    /// This person made it, or is an admin.
    pub may_delete: bool,
    /// So many pictures in it are theirs.
    pub own: u32,
    /// Milliseconds since 1970; in the bin since then.
    pub deleted: Option<i64>,
}

#[derive(uniffi::Record)]
pub struct CommentView {
    pub id: i64,
    pub by_id: i64,
    pub by: String,
    /// Milliseconds since 1970.
    pub time: i64,
    pub text: String,
    pub may_delete: bool,
    pub may_edit: bool,
    pub edited: bool,
    pub answers: Option<i64>,
    pub reactions: Vec<ReactionView>,
}

/// One emoji and everybody who chose it.
#[derive(uniffi::Record)]
pub struct ReactionView {
    pub emoji: String,
    pub by: Vec<String>,
    pub mine: bool,
}

#[derive(uniffi::Enum)]
pub enum NewsView {
    Joined { name: String, invited_by: Option<String> },
    NewDevice { name: String },
    Removed { name: String, by: String },
}

#[derive(uniffi::Record)]
pub struct TakeoverView {
    pub by: String,
    pub days_left: u32,
}

/// One of the families on this device, whether it is the one being shown or not.
#[derive(uniffi::Record)]
pub struct FamilyView {
    pub id: i64,
    pub name: String,
    pub people: u32,
    pub waiting: bool,
    pub spent: bool,
    pub removed: bool,
    /// On the way out: gone as soon as the others have everything.
    pub leaving: bool,
    /// Its colour on this device: a number that no other family here has.
    pub shade: u32,
    /// So many days until the head's decision takes the family from everybody.
    pub ends: Option<u32>,
    /// Pictures that nobody else in the family has yet.
    pub only_here: u32,
    /// Let in, but not looked at since.
    pub fresh: bool,
    /// Pictures arrived there that the person has not seen.
    pub news: bool,
    /// Only if this person may let them in.
    pub asking: Vec<AskingView>,
    /// Who wants to take over from this person.
    pub takeover: Option<String>,
    /// The latest comments of others that the person has not seen, oldest first.
    pub said: Vec<NewsOfComment>,
}

#[derive(uniffi::Record)]
pub struct NewsOfComment {
    pub id: i64,
    pub picture: i64,
    pub by: String,
    pub text: String,
    /// Microseconds since 1970: when it got here.
    pub arrived: i64,
}

#[derive(uniffi::Record)]
pub struct View {
    pub id: i64,
    pub place: Where,
    /// All families on this device in the order they came; none before the first.
    pub families: Vec<FamilyView>,
    pub family: String,
    pub me: i64,
    pub people: Vec<PersonView>,
    pub asking: Vec<AskingView>,
    pub devices: Vec<DeviceView>,
    pub albums: Vec<AlbumView>,
    pub blocks: Vec<BlockView>,
    /// Deleted pictures this person may bring back, the latest first.
    pub bin: Vec<BinView>,
    pub news: Vec<NewsView>,
    pub takeover: Option<TakeoverView>,
    pub may_take_over: bool,
}

#[derive(uniffi::Record)]
pub struct TicketView {
    pub family: String,
    pub invited_by: String,
    pub pictures: u32,
    pub bytes: u64,
    pub own: bool,
}

#[derive(uniffi::Record)]
pub struct NewPicture {
    pub preview: Vec<u8>,
    pub taken: i64,
    pub width: u32,
    pub height: u32,
    pub video_seconds: Option<u32>,
    pub mime: String,
}

#[derive(uniffi::Record)]
pub struct Progress {
    pub here: u32,
    pub all: u32,
}

#[uniffi::export(with_foreign)]
pub trait Listener: Send + Sync {
    /// There is something new to look at.
    fn changed(&self);
}

/// Null if the code is not an invitation of this app.
#[uniffi::export]
pub fn read_ticket(code: String) -> Option<TicketView> {
    Ticket::read(&code).map(|t| TicketView { family: t.family, invited_by: t.invited_by, pictures: t.pictures, bytes: t.bytes, own: t.own })
}

type Index = HashMap<i64, (AlbumId, Hash)>;

/// One family on this device. Nothing of it touches the others: people, keys and albums are its own.
struct Home {
    /// Name of its directory.
    dir: String,
    engine: Arc<Engine>,
    pictures: RwLock<Index>,
}

impl Home {
    /// Zero as long as there is no family.
    fn id(&self) -> i64 {
        self.engine.see(|s| s.saved.family.as_ref().map_or(0, |f| id(&f.seed)))
    }

    fn inside(&self) -> bool {
        self.engine.see(|s| matches!(place(s), Where::Inside) && s.saved.leaving.is_none())
    }

    fn leaving(&self) -> bool {
        self.engine.see(|s| s.saved.leaving.is_some())
    }
}

#[derive(Default)]
struct Homes {
    all: Vec<Arc<Home>>,
    /// Directory of the one being shown.
    current: String,
}

impl Homes {
    fn current(&self) -> Arc<Home> {
        self.all.iter().find(|h| h.dir == self.current).unwrap_or(&self.all[0]).clone()
    }
}

/// The first family has this directory, later ones a number after it.
const OWN: &str = "own";

#[derive(uniffi::Object)]
pub struct Album {
    // Before the runtime, so that it is let go first.
    homes: Arc<RwLock<Homes>>,
    dir: PathBuf,
    place: Arc<Place>,
    /// Only one family at a time comes or goes.
    moving: Arc<tokio::sync::Mutex<()>>,
    runtime: tokio::runtime::Runtime,
    listener: Arc<dyn Listener>,
    pace: Arc<AtomicU64>,
    awake: Arc<tokio::sync::Notify>,
}

/// Where further families come to.
struct Place {
    conductor: net::Conductor,
    dir: PathBuf,
    key: [u8; 32],
    held: AtomicBool,
}

impl Place {
    async fn new_home(&self) -> Result<Arc<Home>> {
        let dir = format!("{OWN}-{}", now());
        let engine = Engine::start(self.conductor.clone(), &self.dir.join(&dir), self.key).await?;
        engine.hold(self.held.load(Ordering::Relaxed)).await?;
        Ok(Arc::new(Home { dir, engine: Arc::new(engine), pictures: Default::default() }))
    }
}

#[uniffi::export]
impl Album {
    #[uniffi::constructor]
    pub fn open(dir: String, key: Vec<u8>, bootstrap: String, relay: String, listener: Arc<dyn Listener>) -> Result<Arc<Self>> {
        let key = key.try_into().map_err(|_| fail("the key must have 32 bytes"))?;
        let dir = PathBuf::from(dir);
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build().map_err(fail)?;
        let began = std::time::Instant::now();
        let conductor = runtime.block_on(Engine::conductor(&dir, &key, &net::Servers { bootstrap, relay }))?;
        let ready = began.elapsed();
        let mut homes = Homes { all: vec![], current: std::fs::read_to_string(dir.join("current")).unwrap_or_default() };
        for name in places(&dir)? {
            let engine = runtime.block_on(Engine::start(conductor.clone(), &dir.join(&name), key))?;
            homes.all.push(Arc::new(Home { dir: name, engine: Arc::new(engine), pictures: Default::default() }));
        }
        if began.elapsed() > Duration::from_secs(1) {
            tracing::warn!("slow start: Holochain {ready:?}, families {:?}", began.elapsed() - ready);
        }
        paint(&homes.all);
        let homes = Arc::new(RwLock::new(homes));
        let (pace, awake) = (Arc::new(AtomicU64::new(1000)), Arc::new(tokio::sync::Notify::new()));
        let moving: Arc<tokio::sync::Mutex<()>> = Default::default();
        let place = Arc::new(Place { conductor, dir: dir.clone(), key, held: Default::default() });
        let mut company = Company::new(&dir, key)?;
        let album = Arc::new(Self {
            homes: homes.clone(),
            dir: dir.clone(),
            place: place.clone(),
            moving: moving.clone(),
            runtime,
            listener: listener.clone(),
            pace: pace.clone(),
            awake: awake.clone(),
        });
        album.runtime.spawn(async move {
            loop {
                let all = homes.read().unwrap().all.clone();
                let rounds = futures::future::join_all(all.iter().map(|h| h.engine.tick())).await;
                // One family in trouble must not stop the others.
                rounds.iter().filter_map(|r| r.as_ref().err()).for_each(|e| tracing::warn!("round failed: {e}"));
                let mut changed = rounds.iter().any(|r| matches!(r, Ok(true)));
                for home in all.iter().filter(|h| h.leaving() || h.engine.see(|s| s.ends().is_some() != s.saved.ends_since.is_some() || s.ends().is_some())) {
                    let gone = async {
                        if !home.engine.part().await? {
                            return Ok(false);
                        }
                        let _moving = moving.lock().await;
                        // Somebody may have come back in this moment.
                        if home.engine.part().await? { clear(&homes, &dir, home).await.map(|_| true) } else { Ok(false) }
                    };
                    match gone.await {
                        Ok(gone) => changed |= gone,
                        Err(e) => tracing::warn!("leaving failed: {e}"),
                    }
                }
                match company.keep(&homes, &place, &moving).await {
                    Ok(new) => changed |= new,
                    Err(e) => tracing::warn!("own devices: {e}"),
                }
                if changed {
                    listener.changed();
                }
                let wait = Duration::from_millis(pace.load(Ordering::Relaxed));
                let _ = tokio::time::timeout(wait, awake.notified()).await;
            }
        });
        Ok(album)
    }

    /// How long to wait between two looks at what is new: short while the app is open.
    pub fn pace(&self, milliseconds: u64) {
        self.pace.store(milliseconds, Ordering::Relaxed);
        self.awake.notify_one();
    }

    /// The phone has a network, or another one than before.
    pub fn online(&self) -> Result<()> {
        if let Some(home) = self.all().first() {
            self.runtime.block_on(home.engine.online())?;
        }
        self.awake.notify_one();
        Ok(())
    }

    /// Holds back all albums; what is here stays readable.
    pub fn hold(&self, hold: bool) -> Result<()> {
        self.place.held.store(hold, Ordering::Relaxed);
        for home in self.all() {
            self.runtime.block_on(home.engine.hold(hold))?;
        }
        Ok(())
    }

    /// The family being shown, and a short look at all others.
    pub fn view(&self) -> View {
        let mut home = self.home();
        // The one being shown may have come to its end.
        if let Some(other) = self.all().into_iter().find(|h| h.inside()).filter(|_| home.id() == 0) {
            match self.show(&other) {
                Ok(()) => home = other,
                Err(e) => tracing::warn!("could not show another family: {e}"),
            }
        }
        let (mut view, index) = home.engine.see(view);
        *home.pictures.write().unwrap() = index;
        if matches!(view.place, Where::Inside) && !home.engine.see(|s| s.saved.visited) {
            if let Err(e) = home.engine.note(|s| s.visited = true) {
                tracing::warn!("could not note the visit: {e}");
            }
        }
        view.families = self.all().iter().filter_map(|h| h.engine.see(family_view)).collect();
        view
    }

    // ---- Families ----

    /// Starts a further family if there is one already, and shows it.
    pub fn found(&self, name: String, family: String, face: Option<Vec<u8>>) -> Result<()> {
        self.run(async {
            let _moving = self.moving.lock().await;
            let home = self.empty_home().await?;
            home.engine.found(&name, &family).await?;
            if let Some(face) = face {
                home.engine.say(family::Fact::Face { picture: face }).await?;
            }
            self.keep(&home);
            self.show(&home)
        })
    }

    /// Asks to be let in. Until then a family that is already here stays in view.
    pub fn join(&self, code: String, name: String, face: Option<Vec<u8>>) -> Result<()> {
        let ticket = Ticket::read(&code).ok_or_else(|| fail("not an invitation"))?;
        self.run(async {
            let _moving = self.moving.lock().await;
            let known = self.all().into_iter().find(|h| h.engine.see(|s| s.saved.family.as_ref().is_some_and(|f| f.seed == ticket.network)));
            if let Some(home) = &known {
                if home.leaving() && home.engine.stay().await? || home.inside() {
                    return self.show(home);
                }
            }
            let home = match known {
                Some(home) => home,
                None => self.empty_home().await?,
            };
            home.engine.join(&ticket, &name).await?;
            if let Some(face) = face.filter(|_| !ticket.own) {
                home.engine.keep_face(face)?;
            }
            self.keep(&home);
            let shown = self.home();
            match self.all().iter().find(|h| h.inside()) {
                Some(other) if !shown.inside() => self.show(other),
                _ => Ok(()),
            }
        })
    }

    /// Shows another family.
    pub fn switch_to(&self, family: i64) -> Result<()> {
        let home = self.family(family)?;
        self.show(&home)?;
        self.listener.changed();
        Ok(())
    }

    /// Takes a family with all pictures off this device. The others in it keep everything.
    pub fn forget(&self, family: i64) -> Result<()> {
        let home = self.family(family)?;
        if !home.engine.hurry()? {
            self.listener.changed();
            return Ok(());
        }
        self.run(async {
            let _moving = self.moving.lock().await;
            if self.all().len() > 1 {
                self.aside(&home).await?;
            }
            clear(&self.homes, &self.dir, &home).await
        })
    }

    /// The person goes. The family disappears from view at once, and from this device as soon as
    /// the others have all pictures and know of it. The head has to name an heir from among the people.
    pub fn leave(&self, family: i64, heir: Option<i64>) -> Result<()> {
        let home = self.family(family)?;
        let heir = heir.map(|h| home.engine.see(|s| s.family.people.keys().find(|p| id(*p) == h).copied()).ok_or_else(|| fail("no such person"))).transpose()?;
        if self.runtime.block_on(home.engine.leave(heir))? {
            return self.forget(family);
        }
        self.run(async {
            let _moving = self.moving.lock().await;
            self.aside(&home).await
        })?;
        self.awake.notify_one();
        Ok(())
    }

    /// Ends a family for everybody. Here it is out of sight at once; the others have thirty days to
    /// save pictures. Only for the head, who can also take it back until then.
    pub fn dissolve(&self, family: i64) -> Result<()> {
        let home = self.family(family)?;
        self.run(async {
            home.engine.dissolve().await?;
            let _moving = self.moving.lock().await;
            self.aside(&home).await
        })
    }

    /// Back into a family that one was about to leave. False if it is too late.
    pub fn stay(&self, family: i64) -> Result<bool> {
        let home = self.family(family)?;
        let back = self.runtime.block_on(home.engine.stay())?;
        if back {
            self.show(&home)?;
        }
        self.listener.changed();
        Ok(back)
    }

    // ---- The family being shown ----

    pub fn invite(&self, own: bool) -> Result<String> {
        self.runtime.block_on(self.home().engine.invite(own))
    }

    pub fn confirm(&self, request: i64) -> Result<()> {
        let (engine, request) = self.request(request)?;
        self.run(engine.confirm(&request))
    }

    pub fn decline(&self, request: i64) -> Result<()> {
        let (engine, request) = self.request(request)?;
        self.say_to(&engine, family::Fact::Decline { request })
    }

    pub fn remove(&self, person: i64) -> Result<()> {
        let person = self.person(person)?;
        self.run(self.home().engine.remove(person))
    }

    pub fn remove_device(&self, device: i64) -> Result<()> {
        let device = self.home().engine.see(|s| s.family.devices.keys().find(|d| id(*d) == device).copied());
        let (home, device) = (self.home(), device.ok_or_else(|| fail("no such device"))?);
        let which = home.engine.see(|s| s.own.get(&device).map(|own| own.id));
        self.run(async {
            home.engine.remove_device(device).await?;
            // Whoever finds a lost phone must not stay in the other families either.
            for other in self.all().iter().filter(|h| h.dir != home.dir && h.inside()) {
                let there = other.engine.see(|s| s.others().find(|(_, own)| Some(own.id) == which).map(|(a, _)| *a));
                if let Some(there) = there {
                    other.engine.remove_device(there).await?;
                }
            }
            Ok(())
        })
    }

    pub fn set_admin(&self, person: i64, on: bool) -> Result<()> {
        let person = self.person(person)?;
        self.run(self.home().engine.set_admin(person, on))
    }

    pub fn hand_over(&self, person: i64) -> Result<()> {
        let person = self.person(person)?;
        self.say(family::Fact::Head { person })
    }

    pub fn take_over(&self) -> Result<()> {
        self.say(family::Fact::Takeover)
    }

    pub fn stop_takeover(&self) -> Result<()> {
        self.say(family::Fact::TakeoverStop)
    }

    /// Gives the family another name. For admins.
    pub fn rename_family(&self, name: String) -> Result<()> {
        self.say(family::Fact::Rename { family: name })
    }

    pub fn rename(&self, name: String) -> Result<()> {
        self.say(family::Fact::Name { name })
    }

    /// The own picture, in all families at once. Nothing takes it away.
    pub fn set_face(&self, picture: Vec<u8>) -> Result<()> {
        if picture.len() > family::MAX_FACE {
            return Err(fail("this picture is too large"));
        }
        self.run(async {
            self.home().engine.say(family::Fact::Face { picture: picture.clone() }).await?;
            for home in self.all() {
                if home.inside() && home.engine.own_face().1 != picture {
                    home.engine.say(family::Fact::Face { picture: picture.clone() }).await?;
                } else if home.engine.see(|s| s.saved.waiting.is_some()) {
                    home.engine.keep_face(picture.clone())?;
                }
            }
            Ok(())
        })
    }

    pub fn face(&self, person: i64) -> Option<Vec<u8>> {
        self.home().engine.see(|s| s.family.people.values().find(|p| id(&p.id) == person).and_then(|p| Some(p.face.as_ref()?.1.clone())))
    }

    /// The person opened the app. Told to each family at most once a day.
    pub fn opened(&self) -> Result<()> {
        for home in self.all().into_iter().filter(|h| !h.leaving()) {
            let due = home.engine.see(|s| s.me().and_then(|me| s.family.people.get(&me)).is_some_and(|p| p.removed.is_none() && p.opened + DAY < now()));
            if due {
                self.run(home.engine.say(family::Fact::Opened))?;
            }
        }
        Ok(())
    }

    // ---- Albums ----

    pub fn new_album(&self, title: String) -> Result<i64> {
        self.run(self.home().engine.new_album(&title, None)).map(|a| id(&a))
    }

    pub fn rename_album(&self, album: i64, title: String) -> Result<()> {
        let (engine, album) = self.album(album)?;
        self.say_to(&engine, family::Fact::Title { album, title })
    }

    /// The pictures stay in the timeline. With `own` this person takes theirs away as well, never those of others.
    pub fn delete_album(&self, album: i64, own: bool) -> Result<()> {
        let (engine, album) = self.album(album)?;
        if own {
            for picture in engine.see(|s| own_pictures(s, &album)) {
                self.run(engine.say_in(&album, album::Fact::Delete { picture }))?;
            }
        }
        self.say_to(&engine, family::Fact::GiveUp { album })
    }

    pub fn restore_album(&self, album: i64) -> Result<()> {
        let (engine, album) = self.album(album)?;
        self.say_to(&engine, family::Fact::RestoreAlbum { album })
    }

    /// Off this phone, once another device promises to keep it.
    pub fn drop_album(&self, album: i64) -> Result<()> {
        let (engine, album) = self.album(album)?;
        self.run(engine.drop_album(album))
    }

    pub fn fetch_album(&self, album: i64) -> Result<()> {
        let (engine, album) = self.album(album)?;
        self.run(engine.fetch_album(album))
    }

    /// `day` counts from 1970; none stands for the whole album.
    pub fn write(&self, album: i64, day: Option<i32>, text: String) -> Result<()> {
        let (engine, album) = self.album(album)?;
        self.run(engine.say_in(&album, album::Fact::Text { day, text })).map(|_| ())
    }

    pub fn text_seen(&self, album: i64, day: Option<i32>) -> Result<()> {
        let (engine, album) = self.album(album)?;
        let seen = engine.see(|s| s.album(&album).and_then(|a| a.texts.get(&day)?.last().map(|t| text_mark(&album, day, t.time))));
        if let Some(seen) = seen {
            engine.note(|s| {
                s.looked.texts.insert(engine::short(&seen));
            })?;
            self.listener.changed();
        }
        Ok(())
    }

    // ---- Pictures ----

    /// Puts a file in, unchanged. Without an album it goes to those of its year. False if it was
    /// there already. Takes over the file descriptor. `family` is named, because the person may
    /// look at another one while pictures are still going in.
    pub fn add(&self, family: i64, album: Option<i64>, file: i32, new: NewPicture) -> Result<bool> {
        // SAFETY: the app hands over a descriptor it has detached, nobody else closes it.
        let file = unsafe { std::fs::File::from_raw_fd(file) };
        let engine = self.family(family)?.engine.clone();
        let album = self.target(&engine, album, new.taken)?;
        let NewPicture { preview, taken, width, height, video_seconds, mime } = new;
        self.run(engine.add(album, file, engine::New { preview, taken, width, height, video_seconds, mime })).map(|p| p.is_some())
    }

    pub fn move_to(&self, picture: i64, album: Option<i64>) -> Result<()> {
        let (engine, from, hash) = self.picture(picture)?;
        let taken = engine.see(|s| s.picture(&from, &hash).map_or(0, |p| p.picture.taken));
        let to = self.target(&engine, album, taken)?;
        if to == from {
            return Ok(());
        }
        self.run(engine.move_to(from, hash, to))
    }

    pub fn delete(&self, picture: i64) -> Result<()> {
        let (engine, album, picture) = self.picture(picture)?;
        self.run(engine.say_in(&album, album::Fact::Delete { picture })).map(|_| ())
    }

    /// Out of the bin again, with everything that was said about it.
    pub fn restore(&self, picture: i64) -> Result<()> {
        let (engine, album, picture) = self.picture(picture)?;
        self.run(engine.say_in(&album, album::Fact::Restore { picture })).map(|_| ())
    }

    pub fn set_cover(&self, picture: i64) -> Result<()> {
        let (engine, album, picture) = self.picture(picture)?;
        self.run(engine.say_in(&album, album::Fact::Cover { picture })).map(|_| ())
    }

    pub fn preview(&self, picture: i64) -> Result<Option<Vec<u8>>> {
        let (engine, album, picture) = self.picture(picture)?;
        self.runtime.block_on(engine.preview(album, picture))
    }

    pub fn progress(&self, picture: i64) -> Result<Progress> {
        let (engine, album, picture) = self.picture(picture)?;
        self.runtime.block_on(engine.progress(album, picture)).map(|(here, all)| Progress { here, all })
    }

    pub fn read(&self, picture: i64, offset: u64, len: u32) -> Result<Vec<u8>> {
        let (engine, album, picture) = self.picture(picture)?;
        self.runtime.block_on(engine.read(album, picture, offset, len))
    }

    /// The people whose device has said that the original is there.
    pub fn who_has(&self, picture: i64) -> Vec<i64> {
        let Ok((engine, album, picture)) = self.picture(picture) else { return vec![] };
        engine.see(|s| s.album(&album).and_then(|a| a.got.get(&picture)).into_iter().flatten().map(|p| id(p)).collect())
    }

    pub fn comments(&self, picture: i64) -> Vec<CommentView> {
        let Ok((engine, album, picture)) = self.picture(picture) else { return vec![] };
        engine.see(|s| {
            let me = s.me().unwrap_or_default();
            let all = s.album(&album).map(|a| a.comments.as_slice()).unwrap_or_default();
            all.iter()
                .filter(|c| c.picture == picture)
                .map(|c| CommentView {
                    id: id(&c.hash),
                    by_id: id(&c.by),
                    by: name(s, &c.by),
                    time: c.time / 1000,
                    text: c.text.clone(),
                    may_delete: c.by == me || s.family.admin(&me),
                    may_edit: c.by == me,
                    edited: c.edited,
                    answers: c.answers.map(|a| id(&a)),
                    reactions: reactions(s, &album, &c.hash),
                })
                .collect()
        })
    }

    pub fn comment(&self, picture: i64, text: String, answers: Option<i64>) -> Result<()> {
        let answers = answers.and_then(|a| self.comment_of(picture, a).ok());
        let (engine, album, picture) = self.picture(picture)?;
        self.run(engine.say_in(&album, album::Fact::Comment { picture, text, origin: None, answers, signed: None })).map(|_| ())
    }

    pub fn edit_comment(&self, picture: i64, comment: i64, text: String) -> Result<()> {
        let comment = self.comment_of(picture, comment)?;
        let (engine, album, _) = self.picture(picture)?;
        self.run(engine.say_in(&album, album::Fact::Edit { comment, text, signed: None })).map(|_| ())
    }

    pub fn reactions(&self, picture: i64) -> Vec<ReactionView> {
        let Ok((engine, album, picture)) = self.picture(picture) else { return vec![] };
        engine.see(|s| reactions(s, &album, &picture))
    }

    /// To the picture, or to one of its comments. Empty takes it away.
    pub fn react(&self, picture: i64, comment: Option<i64>, emoji: String) -> Result<()> {
        let (engine, album, hash) = self.picture(picture)?;
        let to = comment.map_or(Ok(hash), |c| self.comment_of(picture, c))?;
        self.run(engine.say_in(&album, album::Fact::React { to, emoji, origin: None, signed: None })).map(|_| ())
    }

    pub fn delete_comment(&self, picture: i64, comment: i64) -> Result<()> {
        let comment = self.comment_of(picture, comment)?;
        let (engine, album, _) = self.picture(picture)?;
        self.run(engine.say_in(&album, album::Fact::Uncomment { comment })).map(|_| ())
    }

    /// What is new until now has been looked at.
    pub fn seen(&self) -> Result<()> {
        self.home().engine.look()?;
        self.listener.changed();
        Ok(())
    }
}

impl Album {
    fn run<T>(&self, work: impl std::future::Future<Output = Result<T>>) -> Result<T> {
        let result = self.runtime.block_on(work);
        self.listener.changed();
        self.awake.notify_one();
        result
    }

    fn comment_of(&self, picture: i64, comment: i64) -> Result<Hash> {
        let (engine, album, _) = self.picture(picture)?;
        engine.see(|s| s.album(&album)?.comments.iter().find(|c| id(&c.hash) == comment).map(|c| c.hash)).ok_or_else(|| fail("no such comment"))
    }

    fn all(&self) -> Vec<Arc<Home>> {
        self.homes.read().unwrap().all.clone()
    }

    /// The one being shown.
    fn home(&self) -> Arc<Home> {
        self.homes.read().unwrap().current()
    }

    fn family(&self, family: i64) -> Result<Arc<Home>> {
        self.all().into_iter().find(|h| h.id() == family).ok_or_else(|| fail("no such family"))
    }

    /// The one being shown if it has no family yet, or a new one that nobody sees so far.
    async fn empty_home(&self) -> Result<Arc<Home>> {
        if let Some(home) = [self.home()].into_iter().chain(self.all()).find(|h| h.id() == 0) {
            return Ok(home);
        }
        self.place.new_home().await
    }

    /// If this one is being shown, something else takes its place.
    async fn aside(&self, home: &Arc<Home>) -> Result<()> {
        if self.home().dir != home.dir {
            return Ok(());
        }
        let others: Vec<_> = self.all().into_iter().filter(|h| h.dir != home.dir && !h.leaving()).collect();
        let readable = |h: &&Arc<Home>| h.engine.see(|s| matches!(place(s), Where::Removed));
        let next = match others.iter().find(|h| h.inside()).or_else(|| others.iter().find(readable)).or(others.first()) {
            Some(next) => next.clone(),
            None => {
                let new = self.empty_home().await?;
                self.keep(&new);
                new
            }
        };
        self.show(&next)
    }

    fn keep(&self, home: &Arc<Home>) {
        let mut homes = self.homes.write().unwrap();
        if homes.all.iter().all(|h| h.dir != home.dir) {
            homes.all.push(home.clone());
        }
        paint(&homes.all);
    }

    fn show(&self, home: &Arc<Home>) -> Result<()> {
        self.homes.write().unwrap().current.clone_from(&home.dir);
        std::fs::write(self.dir.join("current"), &home.dir).map_err(fail)?;
        home.engine.note(|s| s.visited = true)
    }

    fn say(&self, fact: family::Fact) -> Result<()> {
        self.say_to(&self.home().engine, fact)
    }

    fn say_to(&self, engine: &Engine, fact: family::Fact) -> Result<()> {
        self.run(engine.say(fact)).map(|_| ())
    }

    /// Albums and pictures are found in every family, so that work begun in one ends there.
    fn album(&self, album: i64) -> Result<(Arc<Engine>, AlbumId)> {
        let find = |h: &Arc<Home>| Some((h.engine.clone(), h.engine.see(|s| s.family.albums.keys().find(|a| id(*a) == album).copied())?));
        self.all().iter().find_map(find).ok_or_else(|| fail("no such album"))
    }

    fn target(&self, engine: &Engine, album: Option<i64>, taken: i64) -> Result<AlbumId> {
        match album {
            Some(album) => engine.see(|s| s.family.albums.keys().find(|a| id(*a) == album).copied()).ok_or_else(|| fail("no such album")),
            None => self.runtime.block_on(engine.year(year(taken))),
        }
    }

    fn person(&self, person: i64) -> Result<Hash> {
        self.home().engine.see(|s| s.family.people.keys().find(|p| id(*p) == person).copied()).ok_or_else(|| fail("no such person"))
    }

    /// Whoever asks is answered from anywhere in the app.
    fn request(&self, request: i64) -> Result<(Arc<Engine>, Hash)> {
        let find = |h: &Arc<Home>| Some((h.engine.clone(), h.engine.see(|s| s.asking().map(|a| a.request).find(|r| id(r) == request))?));
        self.all().iter().find_map(find).ok_or_else(|| fail("nobody is asking any more"))
    }

    fn picture(&self, picture: i64) -> Result<(Arc<Engine>, AlbumId, Hash)> {
        let find = |h: &Arc<Home>| h.pictures.read().unwrap().get(&picture).map(|(album, hash)| (h.engine.clone(), *album, *hash));
        find(&self.home()).or_else(|| self.all().iter().find_map(find)).ok_or_else(|| fail("no such picture"))
    }
}

/// Directories of all families on this device, oldest first; there is always one.
/// Gives every family without a colour the first one that is free.
fn paint(homes: &[Arc<Home>]) {
    let shade = |h: &Arc<Home>| h.engine.see(|s| s.saved.shade);
    for home in homes.iter().filter(|h| h.id() != 0 && shade(h).is_none()) {
        let taken: Vec<u32> = homes.iter().filter_map(shade).collect();
        let free = (0..).find(|n| !taken.contains(n));
        if let Err(e) = home.engine.note(|s| s.shade = free) {
            tracing::warn!("could not keep the colour: {e}");
        }
    }
}

/// Takes a family with all its pictures off this device.
async fn clear(homes: &RwLock<Homes>, dir: &Path, home: &Arc<Home>) -> Result<()> {
    home.engine.forget().await?;
    {
        let mut homes = homes.write().unwrap();
        if homes.all.len() < 2 || homes.current().dir == home.dir {
            return Ok(());
        }
        homes.all.retain(|h| h.dir != home.dir);
    }
    std::fs::remove_dir_all(dir.join(&home.dir)).map_err(fail)
}

/// Keeps the devices of this person together: a family on one of them comes to all, and what was
/// looked at on one is not new on another.
struct Company {
    store: store::Store,
    mine: store::Mine,
}

impl Company {
    fn new(dir: &Path, key: [u8; 32]) -> Result<Self> {
        let store = store::Store::new(dir, key)?;
        let mut mine: store::Mine = store.read("mine")?;
        if mine.id == [0; 16] {
            mine.id = family_album_core::original::random().map_err(fail)?;
            store.write("mine", &mine)?;
        }
        Ok(Self { store, mine })
    }

    async fn keep(&mut self, homes: &RwLock<Homes>, place: &Place, moving: &tokio::sync::Mutex<()>) -> Result<bool> {
        let _moving = moving.lock().await;
        let all = homes.read().unwrap().all.clone();
        let seed = |h: &Arc<Home>| h.engine.see(|s| s.saved.family.as_ref().map(|f| f.seed));
        let mut had = self.mine.had.clone();
        had.extend(all.iter().filter(|h| h.engine.see(|s| s.saved.waiting.is_none())).filter_map(seed));
        // A device that was taken out and is confirmed anew gets everything again.
        all.iter().filter(|h| h.engine.see(State::put_out)).filter_map(seed).for_each(|seed| {
            had.remove(&seed);
        });
        if had != self.mine.had {
            self.mine.had = had;
            self.store.write("mine", &self.mine)?;
        }
        let inside: Vec<_> = all.iter().filter(|h| h.inside()).collect();
        let mut changed = same_face(&inside).await?;
        let (mut offers, mut told): (Vec<Offer>, Vec<(Offer, String)>) = Default::default();
        let mut devices: BTreeMap<[u8; 16], BTreeSet<[u8; 32]>> = BTreeMap::new();
        for home in &inside {
            home.engine.see(|s| {
                let me = s.me().map(|me| name(s, &me)).unwrap_or_default();
                offers.extend(s.own.iter().filter(|(a, _)| Some(**a) == s.device()).flat_map(|(_, own)| own.offers.clone()));
                for (_, own) in s.others().filter(|(_, own)| own.id != self.mine.id) {
                    devices.entry(own.id).or_default().extend(&own.had);
                    told.extend(own.offers.iter().map(|o| (o.clone(), me.clone())));
                }
            });
        }
        if devices.is_empty() && !all.iter().any(|h| h.engine.see(|s| s.saved.waiting.as_ref().is_some_and(|w| w.token.is_some()))) {
            return Ok(self.tell(&inside, &[]).await? | changed);
        }

        // What others offer to this device.
        for (offer, name) in told.iter().filter(|(o, _)| o.to == self.mine.id) {
            let Some(ticket) = offer.ticket().filter(|t| !self.mine.had.contains(&t.network)) else { continue };
            let here = homes.read().unwrap().all.iter().find(|h| seed(h) == Some(ticket.network)).cloned();
            let home = match here {
                Some(home) if home.engine.see(State::put_out) => home,
                Some(_) => continue,
                None => place.new_home().await?,
            };
            home.engine.join_with(&ticket, name, Some(offer.token.clone())).await?;
            let mut homes = homes.write().unwrap();
            if homes.all.iter().all(|h| h.dir != home.dir) {
                homes.all.push(home);
            }
            paint(&homes.all);
        }
        // Whoever offered it may have left that family meanwhile. Somebody else can offer it then.
        for home in &all {
            let Some(token) = home.engine.see(|s| s.saved.waiting.as_ref().and_then(|w| w.token.clone())) else { continue };
            if !told.iter().any(|(o, _)| o.token == token) {
                clear(homes, &place.dir, home).await?;
            }
        }

        // What this device offers to others, as long as they do not have it.
        let mut mine: Vec<Offer> = Vec::new();
        for home in inside.iter().filter(|h| h.engine.see(|s| s.ends().is_none())) {
            let Some(seed) = seed(home) else { continue };
            for (to, _) in devices.iter().filter(|(_, had)| !had.contains(&seed)) {
                let before = offers.iter().find(|o| o.to == *to && o.ticket().is_some_and(|t| t.network == seed));
                mine.push(match before {
                    Some(offer) => offer.clone(),
                    None => home.engine.offer(*to).await?,
                });
            }
        }
        changed |= self.tell(&inside, &mine).await?;

        // Any device of this person may open the door, also for what another one has offered.
        offers.extend(told.into_iter().map(|(o, _)| o));
        for home in &inside {
            changed |= home.engine.let_own_in(&offers).await?;
        }
        Ok(changed)
    }

    async fn tell(&self, inside: &[&Arc<Home>], offers: &[Offer]) -> Result<bool> {
        let mut changed = false;
        for home in inside {
            let own = home.engine.see(|s| {
                let here: BTreeSet<[u8; 16]> = s.others().map(|(_, own)| own.id).collect();
                let mut seen = s.saved.looked.clone();
                seen.visited = s.saved.visited;
                Own { id: self.mine.id, had: self.mine.had.clone(), offers: offers.iter().filter(|o| here.contains(&o.to)).cloned().collect(), seen }
            });
            changed |= home.engine.tell_own(own).await?;
        }
        Ok(changed)
    }
}

/// A family that came later, or from another device, gets the picture chosen last.
async fn same_face(inside: &[&Arc<Home>]) -> Result<bool> {
    /// A choice just made may still be on its way here; an older one must not overtake it.
    const SETTLED: i64 = 60_000_000;
    let faces: Vec<_> = inside.iter().map(|h| h.engine.own_face()).collect();
    let Some((last, face)) = faces.iter().max_by_key(|(time, _)| *time).filter(|(time, _)| *time > 0) else { return Ok(false) };
    let mut changed = false;
    for (home, (time, _)) in inside.iter().zip(&faces).filter(|(_, (_, other))| other != face) {
        if *time == 0 || engine::now() - last > SETTLED {
            home.engine.say(family::Fact::Face { picture: face.clone() }).await?;
            changed = true;
        }
    }
    Ok(changed)
}

fn places(dir: &Path) -> Result<Vec<String>> {
    let mut all: Vec<String> = match std::fs::read_dir(dir) {
        Ok(entries) => entries.flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| n == OWN || n.starts_with("own-")).collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![],
        Err(e) => return Err(fail(e)),
    };
    all.sort();
    if all.is_empty() {
        all.push(OWN.into());
    }
    Ok(all)
}

/// Civil year of a time in seconds since 1970 (Howard Hinnant's algorithm).
fn year(seconds: i64) -> i32 {
    let z = seconds.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    (yoe + era * 400 + i64::from(doy >= 306)) as i32
}

fn text_mark(album: &AlbumId, day: Option<i32>, time: i64) -> Hash {
    let mut mark = [0; 32];
    mark[..16].copy_from_slice(album);
    mark[16..20].copy_from_slice(&day.unwrap_or(i32::MIN).to_be_bytes());
    mark[20..28].copy_from_slice(&time.to_be_bytes());
    mark
}

fn name(s: &State, person: &Hash) -> String {
    s.family.people.get(person).map(|p| p.name.clone()).unwrap_or_default()
}

fn place(s: &State) -> Where {
    let (me, family) = (s.me(), &s.family);
    match (&s.saved.family, &s.saved.waiting) {
        (None, _) => Where::Outside,
        (_, Some(w)) => Where::Waiting { family: w.family.clone(), name: w.name.clone(), spent: s.spent(), own: w.own },
        _ if me.is_some_and(|me| !family.active(&me)) || s.device().and_then(|d| family.devices.get(&d)).is_some_and(|d| d.removed.is_some()) => Where::Removed,
        _ => Where::Inside,
    }
}

/// What to know about a family without opening it. None if there is none.
fn family_view(s: &State) -> Option<FamilyView> {
    // Comes from another device of this person and needs nobody's attention until it is there.
    if s.saved.waiting.as_ref().is_some_and(|w| w.token.is_some()) {
        return None;
    }
    let here = place(s);
    let me = s.me().unwrap_or_default();
    let (waiting, removed) = (matches!(here, Where::Waiting { .. }), matches!(here, Where::Removed));
    let leaving = s.saved.leaving.is_some();
    let quiet = waiting || removed || leaving;
    let family = &s.family;
    let arrived = || family.albums.values().filter(|a| a.deleted.is_none()).any(|a| s.album(&a.id).is_some_and(|c| c.pictures.iter().any(|(hash, p)| p.by != me && s.is_new(&a.id, hash, &p.by, p.since))));
    Some(FamilyView {
        id: id(&s.saved.family.as_ref()?.seed),
        name: s.saved.waiting.as_ref().map_or_else(|| family.name.clone(), |w| w.family.clone()),
        people: family.people.values().filter(|p| p.removed.is_none()).count() as u32,
        waiting,
        spent: matches!(here, Where::Waiting { spent: true, .. }),
        removed,
        leaving,
        shade: s.saved.shade.unwrap_or(0),
        ends: s.ends(),
        only_here: s.only_here() as u32,
        fresh: !quiet && !s.visited(),
        news: !quiet && arrived(),
        asking: if quiet { vec![] } else { s.asking().map(|a| asking(s, a)).collect() },
        takeover: family.takeover.as_ref().filter(|_| !leaving && family.people.get(&me).is_some_and(|p| p.role == Role::Head)).map(|t| name(s, &t.by)),
        said: if quiet { vec![] } else { said(s, &me) },
    })
}

fn said(s: &State, me: &Hash) -> Vec<NewsOfComment> {
    // What was said before this person came is not news.
    let since = s.family.people.get(me).map_or(0, |p| p.since).max(s.saved.seen);
    let albums = s.family.albums.values().filter(|a| a.deleted.is_none()).filter_map(|a| Some((a.id, s.album(&a.id)?)));
    let comments = albums.flat_map(|(album, c)| c.comments.iter().filter(move |c| s.is_new(&album, &c.hash, &c.by, c.time)).map(move |c| (s.arrived(&album, &c.hash), c)));
    let mut new: Vec<_> = comments.filter(|(at, c)| *at > since && c.by != *me && !c.moved && c.time > s.family.people.get(me).map_or(0, |p| p.since)).collect();
    new.sort_by_key(|(at, c)| (*at, c.time));
    let few = new.len().saturating_sub(5);
    new.into_iter().skip(few).map(|(arrived, c)| NewsOfComment { id: id(&c.hash), picture: id(&c.picture), by: name(s, &c.by), text: c.text.clone(), arrived }).collect()
}

/// The most chosen first.
fn reactions(s: &State, album: &AlbumId, to: &Hash) -> Vec<ReactionView> {
    let me = s.me().unwrap_or_default();
    let mut all: Vec<ReactionView> = Vec::new();
    for (by, family_album_core::album::Reaction { emoji, .. }) in s.album(album).and_then(|a| a.reactions.get(to)).into_iter().flatten() {
        let at = all.iter().position(|r| r.emoji == *emoji).unwrap_or_else(|| {
            all.push(ReactionView { emoji: emoji.clone(), by: vec![], mine: false });
            all.len() - 1
        });
        all[at].by.push(name(s, by));
        all[at].mine |= *by == me;
    }
    all.sort_by_key(|r| std::cmp::Reverse(r.by.len()));
    all
}

fn asking(s: &State, a: &Asking) -> AskingView {
    AskingView { id: id(&a.request), name: a.name.clone(), invited_by: name(s, &a.invited_by), own: a.own }
}

fn view(s: &State) -> (View, Index) {
    let me = s.me();
    let my = me.unwrap_or_default();
    let family = &s.family;
    let mut index = Index::new();
    let mut shown: HashMap<u64, (AlbumId, Hash, &Shown)> = HashMap::new();
    let mut photos = Vec::new();
    for album in family.albums.values().filter(|a| a.deleted.is_none()) {
        for (hash, picture) in s.album(&album.id).into_iter().flat_map(|a| &a.pictures) {
            let short = id(hash);
            index.insert(short, (album.id, *hash));
            shown.insert(short as u64, (album.id, *hash, picture));
            let taken = picture.picture.taken;
            photos.push(Photo {
                id: short as u64,
                day: taken.div_euclid(86_400) as i32,
                second: taken.rem_euclid(86_400) as u32,
                album: (album.year.is_none() && !loose(s, album)).then_some(id(&album.id) as u64),
            });
        }
    }
    let mut comments: HashMap<Hash, u32> = HashMap::new();
    let mut said: HashMap<Hash, &album::Comment> = HashMap::new();
    for (album, comment) in family.albums.keys().filter_map(|a| Some((a, s.album(a)?))).flat_map(|(id, a)| a.comments.iter().map(move |c| (id, c))) {
        *comments.entry(comment.picture).or_default() += 1;
        if comment.by != my && s.is_new(album, &comment.hash, &comment.by, comment.time) {
            said.insert(comment.picture, comment);
        }
    }
    let admin = family.admin(&my);
    let mut gone: Vec<(&Hash, i64, u64)> = Vec::new();
    for album in family.albums.values().filter(|a| a.deleted.is_none()) {
        for (hash, binned) in s.album(&album.id).into_iter().flat_map(|a| &a.bin) {
            if (admin || binned.shown.by == my) && now() < binned.time + family::BIN {
                let short = id(hash);
                index.insert(short, (album.id, *hash));
                shown.insert(short as u64, (album.id, *hash, &binned.shown));
                gone.push((&binned.by, binned.time, short as u64));
            }
        }
    }
    gone.sort_unstable();
    let picture = |short: u64| {
        let (album, hash, p) = &shown[&short];
        PictureView {
            id: short as i64,
            taken: p.picture.taken,
            by: name(s, &p.by),
            may_delete: admin || p.by == my,
            width: p.picture.width,
            height: p.picture.height,
            bytes: p.picture.header.len,
            video_seconds: p.picture.video_seconds,
            mime: p.picture.mime.clone(),
            comments: comments.get(hash).copied().unwrap_or(0),
            new: p.by != my && s.is_new(album, hash, &p.by, p.since),
            said: said.get(hash).map(|c| SaidView { by: name(s, &c.by), text: c.text.clone() }),
        }
    };
    let blocks = timeline(&photos)
        .into_iter()
        .map(|block| match block {
            Block::Single(day) => BlockView { album: None, pictures: day.photos.into_iter().map(picture).collect() },
            Block::Trip { album, days, .. } => BlockView { album: Some(album as i64), pictures: days.into_iter().flat_map(|d| d.photos).map(picture).collect() },
        })
        .collect();
    const AT_ONCE: i64 = 30_000_000;
    let mut bin: Vec<BinView> = gone
        .chunk_by(|a, b| a.0 == b.0 && b.1 - a.1 < AT_ONCE)
        .map(|all| BinView { pictures: all.iter().map(|(_, _, short)| picture(*short)).collect(), deleted: all[0].1 / 1000 })
        .collect();
    bin.sort_by_key(|b| std::cmp::Reverse(b.deleted));
    let missing = |person: &Hash| -> u32 {
        // What this device has it knows at once; the others tell. Nobody misses a picture that lies on their tablet.
        let got = |c: &album::Contents, p: &Hash| *person == my && s.saved.complete.contains(p) || c.got.get(p).is_some_and(|who| who.contains(person));
        let albums = family.albums.values().filter(|a| a.deleted.is_none()).filter_map(|a| s.album(&a.id));
        albums.map(|c| c.pictures.keys().filter(|p| !got(c, p)).count() as u32).sum()
    };
    let mut people: Vec<_> = family.people.values().filter(|p| p.removed.is_none()).collect();
    people.sort_by_key(|p| (p.since, p.id));
    let people = people
        .into_iter()
        .map(|p| PersonView {
            id: id(&p.id),
            name: p.name.clone(),
            invited_by: p.invited_by.map(|by| name(s, &by)),
            role: match p.role {
                Role::Head => RoleView::Head,
                Role::Admin => RoleView::Admin,
                Role::Member => RoleView::Member,
            },
            missing: missing(&p.id),
            online: s.around.contains_key(&p.id),
            busy: s.around.get(&p.id).copied().unwrap_or(false),
            face: p.face.as_ref().map(|(since, _)| *since),
            days_away: if p.id == my { 0 } else { ((now() - p.opened) / DAY).max(0) as u32 },
        })
        .collect();
    let mut devices: Vec<_> = family
        .devices_now()
        .filter(|(_, d)| d.person == my)
        .map(|(agent, d)| DeviceView { id: id(agent), this: Some(*agent) == s.device(), since: d.since / 1000 })
        .collect();
    devices.sort_by_key(|d| (!d.this, d.since));
    let albums = family.albums.values().filter(|a| a.deleted.is_some() || !loose(s, a)).map(|a| album_view(s, a, &my)).collect();
    let news = family.news.iter().filter(|(time, _)| s.is_news(*time)).filter_map(|(_, news)| match news {
        News::Joined(p) if *p != my => Some(NewsView::Joined { name: name(s, p), invited_by: family.people.get(p).and_then(|p| p.invited_by).map(|by| name(s, &by)) }),
        News::NewDevice(p) if *p != my => Some(NewsView::NewDevice { name: name(s, p) }),
        News::Removed { person, by } if *by != my => Some(NewsView::Removed { name: name(s, person), by: name(s, by) }),
        _ => None,
    });
    let view = View {
        id: s.saved.family.as_ref().map_or(0, |f| id(&f.seed)),
        place: place(s),
        families: vec![],
        family: family.name.clone(),
        me: id(&my),
        people,
        // Everybody sees who waits, but devices of one's own are nobody else's business.
        asking: s.family.asking.iter().filter(|a| !a.own).chain(s.asking().filter(|a| a.own)).map(|a| asking(s, a)).collect(),
        devices,
        albums,
        blocks,
        bin,
        news: news.collect(),
        takeover: family.takeover.as_ref().map(|t| TakeoverView { by: name(s, &t.by), days_left: ((t.effective - now()) / DAY).max(0) as u32 }),
        may_take_over: family.may_take_over(&my, now()),
    };
    (view, index)
}

fn album_view(s: &State, a: &family::Album, my: &Hash) -> AlbumView {
    let contents = s.album(&a.id);
    let texts = contents.into_iter().flat_map(|c| &c.texts).filter_map(|(day, versions)| {
        let last = versions.last()?;
        let mine = versions.iter().rev().find(|t| t.by == *my);
        let changed = last.by != *my && !s.saved.seen_texts.contains(&text_mark(&a.id, *day, last.time)) && s.text_is_new(engine::short(&text_mark(&a.id, *day, last.time)));
        Some(TextView { day: *day, text: last.text.clone(), by: name(s, &last.by), before: mine.filter(|m| changed && m.text != last.text).map(|m| m.text.clone()) })
    });
    let place = s.saved.albums.get(&a.id);
    AlbumView {
        id: id(&a.id),
        title: a.title.clone(),
        year: a.year,
        cover: contents.and_then(|c| c.cover).map(|c| id(&c)),
        texts: texts.collect(),
        place: match place.and_then(|p| p.dropped.as_ref()) {
            Some(d) => Whereabouts::Away { first: d.first, last: d.last, pictures: d.pictures, bytes: d.bytes, cover: d.cover.clone() },
            None if place.is_some_and(|p| p.dropping) => Whereabouts::Leaving,
            None => Whereabouts::Here,
        },
        may_delete: a.year.is_none() && (a.by == *my || s.family.admin(my)),
        own: own_pictures(s, &a.id).len() as u32,
        deleted: a.deleted.map(|t| t / 1000),
    }
}

fn own_pictures(s: &State, album: &AlbumId) -> Vec<Hash> {
    let me = s.me().unwrap_or_default();
    s.album(album).into_iter().flat_map(|a| &a.pictures).filter(|(_, p)| p.by == me).map(|(hash, _)| *hash).collect()
}

/// Given up. One that is not on this device stays, or nobody could get it back.
fn loose(s: &State, album: &family::Album) -> bool {
    album.loose && s.saved.albums.get(&album.id).is_none_or(|p| p.dropped.is_none())
}

#[cfg(test)]
mod tests {
    #[test]
    fn years() {
        for (seconds, year) in [(0, 1970), (-1, 1969), (1_767_225_599, 2025), (1_767_225_600, 2026), (951_782_400, 2000)] {
            assert_eq!(super::year(seconds), year);
        }
    }
}
