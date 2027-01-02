//! Plays through what can happen in a family, always in several orders of arrival.
use family_album_core::album::{self, Contents, Picture};
use family_album_core::family::*;
use family_album_core::keys::DevicePublic;
use family_album_core::original::Header;
use family_album_core::signed::{comment_words, picture_words, seat_words, Signed};
use family_album_core::{Agent, AlbumId, Hash};
use ed25519_dalek::{Signer, SigningKey};
use std::collections::BTreeMap;

const MAMA: Agent = [1; 32];
const PAPA: Agent = [2; 32];
const LINA: Agent = [3; 32];
const NOAH: Agent = [4; 32];
const FIRST: [u8; 8] = [9; 8];

fn public() -> DevicePublic {
    DevicePublic { x25519: [0; 32], ml_kem: vec![] }
}

fn rekey(n: u8, to: &[Agent]) -> Rekey {
    Rekey { key: [n; 8], wrapped: to.iter().map(|a| (*a, Default::default())).collect() }
}

fn key_of(seat: u8) -> SigningKey {
    SigningKey::from_bytes(&[seat; 32])
}

/// The key a device has in an album.
fn seat_of(seat: u8) -> Agent {
    key_of(seat).verifying_key().to_bytes()
}

fn sign(seat: u8, words: &[u8]) -> Signed {
    Signed { seat: seat_of(seat), proof: key_of(seat).sign(words).to_bytes().to_vec().into() }
}

#[derive(Default, Clone)]
struct Log(Vec<Item>);

impl Log {
    fn say(&mut self, author: Agent, time: i64, said: Said) -> Hash {
        let mut hash = [0; 32];
        hash[0] = self.0.len() as u8 + 1;
        self.0.push(Item { hash, author, time, said });
        hash
    }

    fn fact(&mut self, author: Agent, time: i64, fact: Fact) -> Hash {
        self.say(author, time, Said::Fact(fact))
    }

    fn sit(&mut self, device: Agent, time: i64, seat: u8) -> Hash {
        let proof = sign(seat, &seat_words(&[7; 16], &device)).proof;
        self.fact(device, time, Fact::Seat { album: [7; 16], agent: seat_of(seat), proof })
    }

    fn founded() -> Self {
        let mut log = Self::default();
        log.fact(MAMA, 0, Fact::Founded { family: "Muster".into(), name: "Mama".into(), keys: public() });
        log
    }

    fn ask(&mut self, inviter: Agent, new: Agent, own: bool, time: i64) -> Hash {
        let mut id = [0; 16];
        id[0] = self.0.len() as u8;
        self.fact(inviter, time, Fact::Invite { id, own, quiet: false });
        self.say(new, time + 1, Said::Request { invite: id, request: Request { name: format!("P{}", new[0]), keys: public(), proof: Default::default() } })
    }

    fn confirm(&mut self, by: Agent, member: Agent, request: Hash, own: bool, time: i64) {
        self.say(by, time, Said::Confirmation { member, own, admission: Admission { request, keys: vec![FIRST], wrapped: vec![] } });
    }

    fn join(&mut self, inviter: Agent, new: Agent, time: i64) {
        let request = self.ask(inviter, new, false, time);
        self.confirm(MAMA, new, request, false, time + 2);
    }

    /// The result must not depend on the order in which things arrive.
    fn see(&self, now: i64) -> Family {
        let family = Family::replay(MAMA, FIRST, self.0.clone(), now);
        for turn in 0..self.0.len() {
            let mut other = self.0.clone();
            other.rotate_left(turn);
            if turn % 2 == 1 {
                other.reverse();
            }
            assert_eq!(format!("{:?}", Family::replay(MAMA, FIRST, other, now)), format!("{family:?}"));
        }
        family
    }

    /// Mama, Papa, Lina.
    fn three() -> Self {
        let mut log = Self::founded();
        log.join(MAMA, PAPA, 10);
        log.join(PAPA, LINA, 20);
        log
    }
}

#[test]
fn only_an_admin_lets_somebody_in() {
    let mut log = Log::founded();
    log.join(MAMA, PAPA, 10);
    let request = log.ask(PAPA, LINA, false, 20);
    let family = log.see(100);
    assert_eq!(family.asking.len(), 1);
    assert_eq!((family.asking[0].device, family.asking[0].invited_by), (LINA, PAPA));
    log.confirm(PAPA, LINA, request, false, 30);
    assert!(!log.see(100).active(&LINA));
    log.confirm(MAMA, LINA, request, false, 40);
    let family = log.see(100);
    assert!(family.active(&LINA) && family.asking.is_empty());
    assert_eq!(family.people[&LINA].invited_by, Some(PAPA));
    // The same invitation does not work twice.
    let Said::Request { invite, request } = log.0.iter().find(|i| i.author == LINA).unwrap().said.clone() else { panic!() };
    let again = log.say(NOAH, 50, Said::Request { invite, request });
    log.confirm(MAMA, NOAH, again, false, 60);
    assert!(!log.see(100).active(&NOAH));
}

#[test]
fn declined_is_gone_but_may_still_be_let_in() {
    let mut log = Log::founded();
    let request = log.ask(MAMA, LINA, false, 10);
    log.fact(MAMA, 20, Fact::Decline { request });
    assert!(log.see(100).asking.is_empty());
}

#[test]
fn a_slow_clock_does_not_lose_anything() {
    let mut log = Log::founded();
    let request = log.ask(MAMA, PAPA, false, 1000);
    log.confirm(MAMA, PAPA, request, false, 2000);
    // Papa's clock is behind: he speaks "before" he was let in.
    log.fact(PAPA, 500, Fact::Name { name: "Papi".into() });
    assert_eq!(log.see(3000).people[&PAPA].name, "Papi");
}

#[test]
fn removing() {
    let mut log = Log::three();
    log.fact(LINA, 30, Fact::Remove { person: PAPA, keys: rekey(1, &[MAMA, LINA]), knew: None });
    let family = log.see(100);
    assert!(!family.active(&PAPA) && family.key == [1; 8] && family.lacking().is_empty());
    assert_eq!(family.news.last().unwrap().1, News::Removed { person: PAPA, by: LINA });
    // Whoever is out cannot do anything any more, and the head cannot be removed.
    log.fact(PAPA, 30 + DAY, Fact::Remove { person: LINA, keys: rekey(2, &[PAPA]), knew: None });
    log.fact(LINA, 40 + DAY, Fact::Remove { person: MAMA, keys: rekey(3, &[LINA]), knew: None });
    let family = log.see(9 * DAY);
    assert!(family.active(&LINA) && family.active(&MAMA) && family.key == [1; 8]);
}

#[test]
fn removing_each_other_at_once_counts_twice() {
    let mut log = Log::three();
    log.fact(LINA, 30, Fact::Remove { person: PAPA, keys: rekey(1, &[MAMA, LINA]), knew: None });
    log.fact(PAPA, 31, Fact::Remove { person: LINA, keys: rekey(2, &[MAMA, PAPA]), knew: None });
    let family = log.see(100);
    assert!(!family.active(&PAPA) && !family.active(&LINA));
}

#[test]
fn a_key_somebody_missed_is_noticed_and_handed_on() {
    let mut log = Log::founded();
    log.join(MAMA, PAPA, 10);
    let request = log.ask(PAPA, LINA, false, 20);
    log.fact(MAMA, 25, Fact::Remove { person: PAPA, keys: rekey(1, &[MAMA]), knew: None });
    assert!(log.see(100).asking.is_empty(), "an invitation ends with whoever gave it");
    let _ = request;
    let request = log.ask(MAMA, NOAH, false, 30);
    log.confirm(MAMA, NOAH, request, false, 40);
    assert_eq!(log.see(100).lacking(), [(NOAH, [1; 8])]);
    log.fact(MAMA, 50, Fact::Rekey(rekey(1, &[NOAH])));
    let family = log.see(100);
    assert!(family.lacking().is_empty() && family.key == [1; 8]);
}

#[test]
fn only_the_head_names_admins_and_only_they_delete_albums() {
    let mut log = Log::three();
    let album = [7; 16];
    log.fact(PAPA, 30, Fact::Admin { person: PAPA, on: true });
    log.fact(LINA, 31, Fact::Album { id: album, network: [5; 32], title: "Tessin".into(), year: None });
    log.fact(LINA, 32, Fact::DeleteAlbum { album });
    let family = log.see(100);
    assert!(!family.admin(&PAPA) && family.albums[&album].deleted.is_none());
    log.fact(MAMA, 40, Fact::Admin { person: PAPA, on: true });
    log.fact(LINA, 41, Fact::Remove { person: PAPA, keys: rekey(1, &[LINA]), knew: None });
    log.fact(PAPA, 42, Fact::DeleteAlbum { album });
    let family = log.see(100);
    assert!(family.admin(&PAPA) && family.key == FIRST);
    assert_eq!(family.albums[&album].deleted, Some(42));
    assert!(log.see(31 * DAY).albums.is_empty());
    log.fact(MAMA, 5 * DAY, Fact::RestoreAlbum { album });
    assert!(log.see(31 * DAY).albums[&album].deleted.is_none());
}

/// Nobody can check a clock. A sign of life that says otherwise is enough to undo the request.
#[test]
fn takeover_by_a_wrong_clock_comes_to_nothing() {
    let mut log = Log::three();
    log.fact(MAMA, 30, Fact::Admin { person: PAPA, on: true });
    log.fact(PAPA, 22 * DAY, Fact::Takeover);
    assert!(log.see(2 * DAY).takeover.is_none(), "dated three weeks ahead");
    // Today is the third day, Papa's clock is ahead.
    log.fact(MAMA, 3 * DAY, Fact::Opened);
    for day in [3, 23, 29, 40] {
        let family = log.see(day * DAY);
        assert_eq!((family.head(), family.takeover), (Some(MAMA), None));
    }
}

#[test]
fn takeover_needs_absence_and_notice() {
    let mut log = Log::three();
    log.fact(MAMA, 30, Fact::Admin { person: PAPA, on: true });
    log.fact(PAPA, 20 * DAY, Fact::Takeover);
    assert_eq!(log.see(40 * DAY).takeover, None, "too early");
    assert!(!log.see(40 * DAY).may_take_over(&LINA, 40 * DAY));
    log.fact(LINA, 22 * DAY, Fact::Takeover);
    assert_eq!(log.see(40 * DAY).head(), Some(MAMA), "no admin");
    log.fact(PAPA, 23 * DAY, Fact::Takeover);
    assert_eq!(log.see(29 * DAY).takeover, Some(Takeover { by: PAPA, effective: 30 * DAY }));
    let stopped = {
        let mut log = log.clone();
        log.fact(MAMA, 24 * DAY, Fact::Opened);
        assert!(log.see(29 * DAY).takeover.is_some(), "opening the app is not enough");
        log.fact(MAMA, 25 * DAY, Fact::TakeoverStop);
        log.see(40 * DAY)
    };
    assert_eq!(stopped.head(), Some(MAMA));
    // After it took effect the lost phone has no more to say.
    log.fact(MAMA, 31 * DAY, Fact::Admin { person: PAPA, on: false });
    let family = log.see(40 * DAY);
    assert_eq!((family.head(), family.people[&MAMA].role), (Some(PAPA), Role::Member));
    // A sign of life that arrives late undoes it on every device.
    log.fact(MAMA, 10 * DAY, Fact::Opened);
    assert_eq!(log.see(40 * DAY).head(), Some(MAMA));
}

#[test]
fn several_devices_are_one_person() {
    let mut log = Log::three();
    let request = log.ask(PAPA, NOAH, true, 30);
    log.confirm(MAMA, NOAH, request, false, 31);
    log.confirm(LINA, NOAH, request, true, 32);
    assert!(log.see(100).devices.get(&NOAH).is_none(), "only Papa may add his own");
    log.confirm(PAPA, NOAH, request, true, 33);
    let family = log.see(100);
    assert_eq!((family.devices[&NOAH].person, family.people.len()), (PAPA, 3));
    log.fact(NOAH, 40, Fact::RemoveDevice { device: PAPA, keys: rekey(1, &[NOAH, MAMA, LINA]), knew: None });
    log.fact(NOAH, 41, Fact::RemoveDevice { device: NOAH, keys: rekey(2, &[]), knew: None });
    log.fact(PAPA, 42, Fact::Name { name: "Dieb".into() });
    let family = log.see(100);
    assert!(family.active(&PAPA) && family.people[&PAPA].name == "P2" && family.key == [1; 8]);
    assert_eq!(family.devices_now().filter(|(_, d)| d.person == PAPA).count(), 1);
}

#[test]
fn an_album_leaves_a_phone_only_if_somebody_keeps_it() {
    let mut log = Log::three();
    let album = [7; 16];
    log.fact(LINA, 31, Fact::Album { id: album, network: [5; 32], title: "Tessin".into(), year: None });
    log.fact(PAPA, 32, Fact::Has { album, pictures: 3 });
    log.fact(LINA, 33, Fact::MayDrop { album });
    log.fact(PAPA, 34, Fact::Keep { album, to: LINA });
    assert!(log.see(100).albums[&album].drops[&LINA].1.contains(&PAPA));
    // Papa now wants the same; his promise no longer counts and nobody can promise him.
    log.fact(PAPA, 35, Fact::MayDrop { album });
    log.fact(LINA, 36, Fact::Keep { album, to: PAPA });
    let family = log.see(100);
    assert!(family.albums[&album].drops.values().all(|(_, keepers)| keepers.is_empty()));
}

fn picture(n: u8) -> Picture {
    let header = Header { id: [n; 32], len: 1, pieces: 1 };
    Picture { key: FIRST, header: header.clone(), checksum: [n; 32], pieces: vec![[n; 32]], preview: (header, [0; 32]), taken: 0, width: 1, height: 1, video_seconds: None, mime: "image/jpeg".into(), origin: None, signed: None }
}

#[test]
fn album_rules() {
    let mut log = Log::three();
    for (person, seat) in [(MAMA, 11), (PAPA, 12), (LINA, 13)] {
        log.sit(person, 30, seat);
    }
    log.fact(MAMA, 1000, Fact::Remove { person: LINA, keys: rekey(1, &[MAMA, PAPA]), knew: None });
    let family = log.see(2000);
    let mut items = Vec::new();
    let mut say = |seat: u8, time: i64, fact| {
        let hash = [items.len() as u8 + 1; 32];
        items.push(album::Item { hash, author: seat_of(seat), time, fact });
        hash
    };
    let mine = say(12, 100, album::Fact::Picture(picture(1).into()));
    let hers = say(13, 101, album::Fact::Picture(picture(2).into()));
    let twice = say(13, 102, album::Fact::Picture(picture(1).into()));
    let late = say(13, 1001, album::Fact::Picture(picture(3).into()));
    let stranger = say(99, 103, album::Fact::Picture(picture(4).into()));
    say(13, 104, album::Fact::Delete { picture: mine });
    say(12, 105, album::Fact::Comment { picture: twice, text: "schön".into(), origin: None, answers: None, signed: None });
    let rude = say(13, 106, album::Fact::Comment { picture: hers, text: "x".into(), origin: None, answers: None, signed: None });
    say(12, 107, album::Fact::Uncomment { comment: rude });
    say(12, 108, album::Fact::Text { day: None, text: "a".into() });
    say(13, 109, album::Fact::Text { day: None, text: "b".into() });
    let first = say(12, 112, album::Fact::Comment { picture: hers, text: "wo?".into(), origin: None, answers: None, signed: None });
    let answer = say(13, 113, album::Fact::Comment { picture: hers, text: "am Seee".into(), origin: None, answers: Some(first), signed: None });
    say(13, 114, album::Fact::Edit { comment: answer, text: "am See".into(), signed: None });
    say(12, 115, album::Fact::Edit { comment: answer, text: "not mine".into(), signed: None });
    let deleted = say(13, 115, album::Fact::Comment { picture: hers, text: "oh".into(), origin: None, answers: None, signed: None });
    say(13, 116, album::Fact::Uncomment { comment: deleted });
    let gone = say(12, 116, album::Fact::Comment { picture: hers, text: "weg".into(), origin: None, answers: Some(deleted), signed: None });
    for (seat, time, to, emoji) in [(12, 117, answer, "👍"), (12, 118, answer, "❤️"), (13, 119, hers, "😂"), (13, 120, hers, ""), (12, 121, twice, "😮"), (13, 122, deleted, "👍")] {
        say(seat, time, album::Fact::React { to, emoji: emoji.into(), origin: None, signed: None });
    }
    say(12, 123, album::Fact::Got { pictures: vec![hers, late] });
    let all = Contents::replay(&family, items.clone());
    assert_eq!(all.pictures.keys().copied().collect::<Vec<_>>(), [mine, hers]);
    assert!(!all.pictures.contains_key(&late) && !all.pictures.contains_key(&stranger));
    assert_eq!(all.comments.iter().map(|c| c.picture).collect::<Vec<_>>(), [mine, hers, hers, hers, hers]);
    let said = |hash| all.comments.iter().find(|c| c.hash == hash).unwrap();
    assert_eq!((said(answer).text.as_str(), said(answer).edited, said(answer).answers), ("am See", true, Some(first)));
    assert_eq!(said(gone).answers, None, "the answered one was deleted");
    let reactions: Vec<_> = all.reactions.iter().map(|(to, who)| (*to, who.values().map(|r| r.emoji.as_str()).collect::<Vec<_>>())).collect();
    assert_eq!(reactions, [(mine, vec!["😮"]), (answer, vec!["❤️"])]);
    assert_eq!((all.got[&hers].len(), all.got[&mine].len(), all.got.len()), (2, 2, 2));
    assert_eq!(all.texts[&None].iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    items.reverse();
    assert_eq!(Contents::replay(&family, items.clone()), all);
    // The head deletes everything, others only their own.
    items.push(album::Item { hash: [200; 32], author: seat_of(11), time: 110, fact: album::Fact::Delete { picture: hers } });
    items.push(album::Item { hash: [201; 32], author: seat_of(12), time: 111, fact: album::Fact::Moved { picture: mine, to: [8; 16], checksum: [1; 32] } });
    let mut all = Contents::replay(&family, items);
    assert_eq!(all.pictures.len(), 1);
    all.let_go(&BTreeMap::new());
    assert_eq!(all.pictures.len(), 1, "not there yet, so it stays");
    let there = Contents::replay(&family, vec![item(90, 12, 112, album::Fact::Picture(picture(1).into()))]);
    all.let_go(&BTreeMap::from([([8; 16], there.arrived())]));
    assert!(all.pictures.is_empty());
}

#[test]
fn a_device_of_ones_own_is_asked_about_and_only_for_a_while() {
    let mut log = Log::three();
    let request = log.ask(PAPA, NOAH, true, 30);
    let asking = |log: &Log| log.see(100).asking.clone();
    let [one] = &asking(&log)[..] else { panic!("nobody asked") };
    assert_eq!((one.request, one.invited_by, one.own, one.until), (request, PAPA, true, Some(30 + OWN_CODE)));
    log.fact(MAMA, 40, Fact::Decline { request });
    assert_eq!(asking(&log).len(), 1, "not even the head answers for him");
    log.fact(PAPA, 41, Fact::Decline { request });
    assert!(asking(&log).is_empty(), "he may, without being an admin");
}

#[test]
fn a_clock_set_forward_does_not_make_anybody_head() {
    let mut log = Log::three();
    log.fact(MAMA, 30, Fact::Admin { person: PAPA, on: true });
    assert!(log.see(DAY).admin(&PAPA));
    log.fact(PAPA, 40 * DAY, Fact::Takeover);
    log.fact(PAPA, 60 * DAY, Fact::Opened);
    assert_eq!(log.see(DAY).head(), Some(MAMA), "the weeks have to pass for real");
}

#[test]
fn nobody_hands_keys_to_whom_a_removed_person_let_in() {
    let mut log = Log::three();
    log.fact(MAMA, 30, Fact::Admin { person: PAPA, on: true });
    log.fact(MAMA, 50, Fact::Admin { person: PAPA, on: false });
    log.fact(MAMA, 60, Fact::Remove { person: PAPA, keys: rekey(1, &[MAMA, LINA]), knew: None });
    // Written after the removal, but dated before it.
    let request = log.ask(PAPA, NOAH, false, 40);
    log.confirm(PAPA, NOAH, request, false, 42);
    assert!(!log.see(100).devices.contains_key(&NOAH));
}

#[test]
fn whom_a_removed_person_let_in_late_is_asked_about_again() {
    let mut log = Log::three();
    log.fact(MAMA, 30, Fact::Admin { person: PAPA, on: true });
    let request = log.ask(PAPA, NOAH, false, 40);
    log.confirm(PAPA, NOAH, request, false, 42);
    log.fact(MAMA, 50, Fact::Admin { person: PAPA, on: false });
    let mut knew = log.clone();
    log.fact(LINA, 60, Fact::Remove { person: PAPA, keys: rekey(1, &[MAMA, LINA]), knew: None });
    assert!(!log.see(100).active(&NOAH));
    // Who had long been there stays, and the key has reached them.
    knew.fact(LINA, 60, Fact::Remove { person: PAPA, keys: rekey(1, &[MAMA, LINA, NOAH]), knew: None });
    assert!(knew.see(100).active(&NOAH) && knew.see(100).lacking().is_empty());
}

#[test]
fn a_stolen_device_lets_no_other_in_afterwards() {
    let mut log = Log::three();
    log.fact(MAMA, 30, Fact::Admin { person: PAPA, on: true });
    let tablet = log.ask(PAPA, NOAH, true, 40);
    log.confirm(PAPA, NOAH, tablet, true, 42);
    // The tablet is stolen and brings another one in, dated back.
    let stranger = [9; 32];
    let request = log.ask(NOAH, stranger, true, 50);
    log.confirm(NOAH, stranger, request, true, 52);
    log.fact(PAPA, 60, Fact::RemoveDevice { device: NOAH, keys: rekey(1, &[MAMA, PAPA, LINA]), knew: None });
    let family = log.see(100);
    assert!(!family.devices.contains_key(&stranger) && family.lacking().is_empty());
}

#[test]
fn nobody_drops_an_admin_by_leaving_them_out() {
    let mut log = Log::three();
    log.fact(MAMA, 30, Fact::Admin { person: PAPA, on: true });
    let request = log.ask(PAPA, NOAH, false, 40);
    log.confirm(PAPA, NOAH, request, false, 42);
    log.fact(MAMA, 44, Fact::Admin { person: NOAH, on: true });
    log.fact(MAMA, 46, Fact::Admin { person: PAPA, on: false });
    log.fact(LINA, 60, Fact::Remove { person: PAPA, keys: rekey(1, &[MAMA, LINA]), knew: None });
    let family = log.see(100);
    assert!(family.active(&NOAH));
    assert_eq!(family.lacking(), vec![(NOAH, [1; 8])]);
}

#[test]
fn who_leaves_does_not_know_the_next_key() {
    let mut log = Log::three();
    log.fact(PAPA, 30, Fact::Remove { person: PAPA, keys: rekey(1, &[MAMA, LINA]), knew: None });
    assert!(log.see(100).needs_new_key());
    log.fact(LINA, 40, Fact::NewKey(rekey(2, &[MAMA, LINA])));
    // Mama noticed at the same moment.
    log.fact(MAMA, 41, Fact::NewKey(rekey(3, &[MAMA, LINA])));
    let family = log.see(100);
    assert!(!family.needs_new_key() && family.lacking().is_empty());
    assert_eq!(family.key, [2; 8]);
}

#[test]
fn everybody_has_only_their_own_face() {
    let mut log = Log::three();
    log.fact(PAPA, 30, Fact::Face { picture: vec![1, 2, 3] });
    log.fact(LINA, 31, Fact::Face { picture: vec![0; 100_001] });
    let face = |f: &Family, who| f.people[&who].face.clone();
    let family = log.see(100);
    assert_eq!((face(&family, PAPA), face(&family, MAMA), face(&family, LINA)), (Some((30, vec![1, 2, 3])), None, None));
    log.fact(PAPA, 40, Fact::Face { picture: vec![] });
    assert_eq!(face(&log.see(100), PAPA), None);
}

#[test]
fn who_never_got_the_key_makes_a_new_one() {
    let mut log = Log::three();
    log.fact(MAMA, 30, Fact::RemoveDevice { device: MAMA, keys: rekey(9, &[]), knew: None });
    log.fact(LINA, 31, Fact::NewKey(rekey(8, &[MAMA, PAPA, LINA])));
    assert_eq!(log.see(100).key, FIRST, "nobody needs one");
    log.fact(MAMA, 40, Fact::Remove { person: PAPA, keys: rekey(1, &[MAMA]), knew: None });
    assert_eq!(log.see(100).lacking(), vec![(LINA, [1; 8])]);
    log.fact(LINA, 50, Fact::NewKey(rekey(2, &[MAMA, LINA])));
    assert_eq!(log.see(100).key, [2; 8]);
}

fn shared() -> Log {
    let mut log = Log::three();
    log.fact(MAMA, 30, Fact::Album { id: [7; 16], network: [5; 32], title: "Tessin".into(), year: None });
    for (person, seat) in [(MAMA, 11), (PAPA, 12), (LINA, 13)] {
        log.sit(person, 31, seat);
    }
    log
}

fn item(n: u8, seat: u8, time: i64, fact: album::Fact) -> album::Item {
    album::Item { hash: [n; 32], author: seat_of(seat), time, fact }
}

#[test]
fn nobody_speaks_for_somebody_else() {
    let family = shared().see(100);
    let moved = |by, signed| Picture { origin: Some((by, 5)), signed, ..picture(1) };
    let words = picture_words(&[1; 32], &[1; 32]);
    let by = |p: Picture| Contents::replay(&family, vec![item(1, 12, 50, album::Fact::Picture(p.into()))]).pictures[&[1; 32]].by;
    assert_eq!(by(moved(LINA, None)), PAPA);
    assert_eq!(by(moved(LINA, Some(sign(12, &words)))), PAPA);
    assert_eq!(by(moved(MAMA, Some(sign(13, &words)))), PAPA);
    assert_eq!(by(moved(LINA, Some(sign(13, &words)))), LINA, "really hers");
    let words = comment_words(&[1; 32], "schön");
    for (text, origin) in [("schön", LINA), ("blöd", PAPA)] {
        let fact = album::Fact::Comment { picture: [1; 32], text: text.into(), origin: Some((LINA, 5)), answers: None, signed: Some(sign(13, &words)) };
        let all = Contents::replay(&family, vec![item(1, 12, 50, album::Fact::Picture(picture(1).into())), item(2, 12, 51, fact)]);
        assert_eq!(all.comments[0].by, origin);
    }
    let fact = album::Fact::React { to: [1; 32], emoji: "👎".into(), origin: Some(LINA), signed: Some(sign(12, b"x")) };
    assert!(Contents::replay(&family, vec![item(1, 12, 50, album::Fact::Picture(picture(1).into())), item(2, 12, 51, fact)]).reactions.is_empty());
}

#[test]
fn nobody_takes_the_key_of_somebody_else() {
    let mut log = shared();
    let proof = sign(13, &seat_words(&[7; 16], &LINA)).proof;
    log.fact(PAPA, 1, Fact::Seat { album: [7; 16], agent: seat_of(13), proof });
    log.fact(PAPA, 30, Fact::Seat { album: [7; 16], agent: seat_of(13), proof: vec![0; 64].into() });
    assert_eq!(log.see(100).owner(&seat_of(13)), Some(LINA));
}

#[test]
fn pictures_that_cannot_be_are_left_out() {
    let family = shared().see(100);
    for broken in [Picture { pieces: vec![], ..picture(1) }, Picture { header: Header { id: [1; 32], len: u64::MAX, pieces: 1 }, ..picture(1) }] {
        assert!(Contents::replay(&family, vec![item(1, 12, 50, album::Fact::Picture(broken.into()))]).pictures.is_empty());
    }
}

#[test]
fn whoever_was_removed_cannot_date_back() {
    let mut log = shared();
    let title = log.fact(PAPA, 40, Fact::Title { album: [7; 16], title: "Ticino".into() });
    let missed = log.fact(PAPA, 41, Fact::Rename { family: "x".into() });
    let knew = Some(known(&[title, [1; 32]]));
    log.fact(MAMA, 100, Fact::Remove { person: PAPA, keys: rekey(1, &[MAMA, LINA]), knew });
    log.fact(PAPA, 99, Fact::Remove { person: LINA, keys: rekey(2, &[MAMA, PAPA]), knew: Some(vec![].into()) });
    let forged = log.fact(PAPA, 98, Fact::Title { album: [7; 16], title: "böse".into() });
    let family = log.see(1000);
    assert!(family.active(&LINA) && !family.active(&PAPA) && family.key == [1; 8]);
    assert_eq!(family.albums[&[7; 16]].title, "Ticino");
    let items = |_| vec![
        item(1, 12, 50, album::Fact::Picture(picture(1).into())),
        item(2, 12, 51, album::Fact::Picture(picture(2).into())),
        item(3, 12, 60, album::Fact::Delete { picture: [2; 32] }),
        item(9, 12, 99, album::Fact::Delete { picture: [1; 32] }),
    ];
    let all = Contents::replay(&family, items(()));
    assert_eq!((all.pictures.len(), all.unheard.len()), (2, 2));
    // Somebody else had heard of one more thing. Whoever was removed cannot vouch for themselves.
    log.fact(LINA, 101, Fact::Knew { device: PAPA, items: known(&[[3; 32], missed]) });
    log.fact(PAPA, 97, Fact::Knew { device: PAPA, items: known(&[forged, [9; 32]]) });
    let family = log.see(1000);
    assert_eq!(family.albums[&[7; 16]].title, "Ticino");
    assert_eq!(Contents::replay(&family, items(())).pictures.keys().collect::<Vec<_>>(), [&[1; 32]]);
}

/// Nobody can tell who was first, so both are out, but nobody else.
#[test]
fn striking_back_reaches_only_whoever_did_it() {
    let mut log = Log::three();
    log.join(MAMA, NOAH, 40);
    let none = || Some(known(&[]));
    log.fact(LINA, 1_000_000_000, Fact::Remove { person: PAPA, keys: rekey(1, &[MAMA, LINA, NOAH]), knew: none() });
    log.fact(PAPA, 50, Fact::Remove { person: NOAH, keys: rekey(2, &[MAMA, PAPA, LINA]), knew: none() });
    assert!(log.see(2_000_000_000).active(&NOAH));
    log.fact(PAPA, 51, Fact::Remove { person: LINA, keys: rekey(3, &[MAMA, PAPA, NOAH]), knew: none() });
    let family = log.see(2_000_000_000);
    assert!(family.active(&NOAH) && family.active(&MAMA) && !family.active(&PAPA) && !family.active(&LINA));
}

#[test]
fn leaving_says_what_one_had_said() {
    let mut log = shared();
    let title = log.fact(PAPA, 40, Fact::Title { album: [7; 16], title: "Ticino".into() });
    log.fact(PAPA, 50, Fact::Remove { person: PAPA, keys: rekey(1, &[MAMA, LINA]), knew: Some(known(&[title])) });
    log.fact(PAPA, 45, Fact::Title { album: [7; 16], title: "böse".into() });
    let family = log.see(100);
    assert!(!family.active(&PAPA) && family.left(&PAPA));
    assert_eq!(family.albums[&[7; 16]].title, "Ticino");
}

/// Everybody in the family can read a quiet invitation. Only the device it was made for may use it.
#[test]
fn a_quiet_invitation_fits_one_device_only() {
    use family_album_core::keys::InviteSecret;
    use family_album_core::own::{proof, Offer};
    use family_album_core::ticket::Ticket;
    let (id, token) = ([5; 16], InviteSecret([6; 32]));
    let ticket = |invite| Ticket { network: [1; 32], founder: MAMA, invite, secret: InviteSecret([2; 32]), own: true, pictures: 0, bytes: 0, family: "Wandern".into(), invited_by: "Mama".into() };
    let offer = Offer { to: [1; 16], code: ticket(id).code(), token: token.clone() };
    let mut log = Log::founded();
    log.fact(MAMA, 1, Fact::Invite { id, own: true, quiet: true });
    let seen = proof(&token, &NOAH).unwrap();
    for (device, shown) in [(NOAH, seen.clone()), (PAPA, seen), (LINA, Default::default())] {
        log.say(device, 2, Said::Request { invite: id, request: Request { name: "Tablet".into(), keys: public(), proof: shown } });
    }
    let family = Family::replay(MAMA, FIRST, log.0.clone(), 20 * 60_000_000);
    let fits: Vec<Agent> = family.asking.iter().filter(|a| offer.fits(a)).map(|a| a.device).collect();
    assert_eq!((family.asking.len(), fits), (3, vec![NOAH]), "also long after ten minutes");
    let other = Offer { code: ticket([8; 16]).code(), ..offer };
    assert!(!family.asking.iter().any(|a| other.fits(a)));
    // An ordinary invitation is never answered without a person.
    log.0[1].said = Said::Fact(Fact::Invite { id, own: true, quiet: false });
    let family = Family::replay(MAMA, FIRST, log.0, 3);
    let open = Offer { to: [1; 16], code: ticket(id).code(), token };
    assert!(family.asking.len() == 3 && !family.asking.iter().any(|a| open.fits(a)));
}

#[test]
fn own_devices_understand_each_other_and_nobody_else() {
    use family_album_core::keys::DeviceSecret;
    use family_album_core::own::Own;
    let (phone, papa) = (DeviceSecret::generate().unwrap(), DeviceSecret::generate().unwrap());
    let lengths: Vec<usize> = [0u8, 3].iter().map(|n| {
        let own = Own { id: [1; 16], had: (0..*n).map(|i| [i; 32]).collect(), offers: vec![], seen: Default::default() };
        let sealed = own.seal([(&MAMA, &phone.public())].into_iter()).unwrap();
        assert_eq!(Own::open(&sealed, &MAMA, &phone), Some(own));
        assert!(Own::open(&sealed, &MAMA, &papa).is_none() && Own::open(&sealed, &PAPA, &papa).is_none());
        sealed[0].1.len()
    }).collect();
    assert!(lengths[0].abs_diff(lengths[1]) < 8, "the length says nothing: {lengths:?}");
}

#[test]
fn a_deleted_picture_comes_back_from_the_bin() {
    let mut log = Log::three();
    log.fact(MAMA, 20, Fact::Album { id: [7; 16], network: [8; 32], title: "Tessin".into(), year: None });
    for (device, seat) in [(MAMA, 11), (PAPA, 12), (LINA, 13)] {
        log.sit(device, 21, seat);
    }
    let family = log.see(2000);
    let item = |n: u8, seat: u8, time: i64, fact| album::Item { hash: [n; 32], author: seat_of(seat), time, fact };
    let (one, day) = ([1; 32], 24 * 60 * 60_000_000i64);
    let base = || vec![
        item(1, 12, 100, album::Fact::Picture(picture(1).into())),
        item(2, 13, 101, album::Fact::Comment { picture: one, text: "schön".into(), origin: None, answers: None, signed: None }),
        item(3, 12, 102, album::Fact::Delete { picture: one }),
    ];
    let with = |more: Vec<album::Item>| {
        let mut items = base();
        items.extend(more);
        let all = Contents::replay(&family, items.clone());
        items.reverse();
        assert_eq!(Contents::replay(&family, items), all);
        (all.pictures.len(), all.bin.len(), all.comments.len())
    };
    let back = |n, seat, time| item(n, seat, time, album::Fact::Restore { picture: one });
    assert_eq!(with(vec![]), (0, 1, 0));
    assert_eq!(with(vec![back(4, 13, 103)]), (0, 1, 0), "not hers");
    assert_eq!(with(vec![back(4, 12, 103)]), (1, 0, 1), "his own, and what was said about it");
    assert_eq!(with(vec![back(4, 11, 103)]), (1, 0, 1), "an admin");
    assert_eq!(with(vec![back(4, 12, 103), item(5, 11, 104, album::Fact::Delete { picture: one })]), (0, 1, 0), "and gone again");
    assert_eq!(with(vec![back(4, 12, 102 + 30 * day)]), (0, 1, 0), "too late");
}

#[test]
fn whoever_made_an_album_or_an_admin_gives_it_up() {
    let mut log = Log::three();
    let (lina, papa, year) = ([7; 16], [8; 16], [9; 16]);
    log.fact(LINA, 31, Fact::Album { id: lina, network: [5; 32], title: "Tessin".into(), year: None });
    log.fact(PAPA, 31, Fact::Album { id: papa, network: [6; 32], title: "Garten".into(), year: None });
    log.fact(LINA, 31, Fact::Album { id: year, network: [4; 32], title: String::new(), year: Some(2026) });
    for album in [lina, papa, year] {
        log.fact(LINA, 32, Fact::GiveUp { album });
    }
    let family = log.see(100);
    assert!(family.albums[&lina].loose, "her own");
    assert!(!family.albums[&papa].loose, "not that of somebody else");
    assert!(!family.albums[&year].loose, "a year is no album");
    assert!(family.albums.values().all(|a| a.deleted.is_none()), "the pictures stay");
    log.fact(MAMA, 33, Fact::GiveUp { album: papa });
    assert!(log.see(100).albums[&papa].loose, "an admin may");
}

#[test]
fn a_moved_picture_is_in_one_place_only() {
    let family = shared().see(100);
    let (a, b, c) = ([21; 16], [22; 16], [23; 16]);
    let put = |n, time| item(n, 12, time, album::Fact::Picture(picture(1).into()));
    let copy = |n, time| item(n, 12, time, album::Fact::Picture(Picture { origin: Some((PAPA, 50)), signed: Some(sign(12, &picture_words(&[1; 32], &[1; 32]))), ..picture(1) }.into()));
    let moved = |n, time, picture: u8, to| item(n, 12, time, album::Fact::Moved { picture: [picture; 32], to, checksum: [1; 32] });
    let delete = |n, seat, picture: u8| item(n, seat, 90, album::Fact::Delete { picture: [picture; 32] });
    // What each album shows, when all are read anew and when only the first one is.
    let shown = |logs: Vec<(AlbumId, Vec<album::Item>)>| {
        let read = |i: usize| Contents::replay(&family, logs[i].1.clone());
        let mut all: Vec<Contents> = (0..logs.len()).map(read).collect();
        for again in [None, Some(0), Some(0)] {
            if let Some(i) = again {
                all[i] = read(i);
            }
            let there: BTreeMap<_, _> = logs.iter().zip(&all).map(|((id, _), c)| (*id, c.arrived())).collect();
            all.iter_mut().for_each(|c| c.let_go(&there));
        }
        all.iter().map(|c| c.pictures.len()).collect::<Vec<_>>()
    };
    assert_eq!(shown(vec![(a, vec![put(1, 50), moved(2, 60, 1, b)]), (b, vec![])]), [1, 0], "not there yet");
    assert_eq!(shown(vec![(a, vec![put(1, 50), moved(2, 60, 1, b)]), (b, vec![copy(3, 60)])]), [0, 1]);
    assert_eq!(shown(vec![(a, vec![put(1, 50), moved(2, 60, 1, b)]), (b, vec![copy(3, 60), delete(4, 12, 3)])]), [0, 0], "deleted there");
    // Somebody else puts the same file there and deletes it.
    let other = item(3, 13, 60, album::Fact::Picture(picture(1).into()));
    assert_eq!(shown(vec![(a, vec![put(1, 50), moved(2, 60, 1, b)]), (b, vec![other, delete(4, 13, 3)])]), [1, 0], "it was not hers");
    assert_eq!(shown(vec![(a, vec![put(1, 50), moved(2, 60, 1, b)]), (b, vec![copy(3, 60), moved(4, 70, 3, c)]), (c, vec![copy(5, 70)])]), [0, 0, 1], "and on");
    for back in [0, 9] {
        assert_eq!(shown(vec![(a, vec![put(1, 50), moved(2, 60, 1, b), copy(back, 70)]), (b, vec![copy(3, 60), moved(4, 70, 3, a)])]), [1, 0], "and back");
    }
}
