//! Pictures in a grid, albums as covers, and one picture in full.

use crate::core::{paint, Core};
use crate::deeds;
use crate::talk::Talk;
use crate::zoom::Zoom;
use crate::texts::{self, Words};
use crate::tr;
use crate::video::Film;
use crate::window::Shown;
use adw::prelude::*;
use adw::subclass::prelude::*;
use family_album_node::{AlbumView, PictureView, RoleView, View, Where, Whereabouts};
use gtk::{gdk, gio, glib};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

/// Previews kept ready; each takes almost 1 MB.
const READY: usize = 300;

thread_local! {
    static PREVIEWS: RefCell<VecDeque<(i64, gdk::Texture)>> = const { RefCell::new(VecDeque::new()) };
}

mod tile {
    use super::*;

    /// A square picture that fills the width it gets.
    #[derive(Default)]
    pub struct Tile {
        pub whole: gtk::Overlay,
        pub picture: gtk::Picture,
        pub shows: Cell<i64>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Tile {
        const NAME: &'static str = "LeporelloTile";
        type Type = super::Tile;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Tile {
        fn constructed(&self) {
            self.parent_constructed();
            self.picture.set_content_fit(gtk::ContentFit::Cover);
            self.picture.set_can_shrink(true);
            self.whole.set_child(Some(&self.picture));
            self.whole.set_parent(&*self.obj());
            self.obj().set_overflow(gtk::Overflow::Hidden);
            self.obj().add_css_class("card");
        }

        fn dispose(&self) {
            self.whole.unparent();
        }
    }

    impl WidgetImpl for Tile {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let side = if orientation == gtk::Orientation::Vertical && for_size > 0 { for_size } else { 104 };
            (side, side.max(if for_size > 0 { 0 } else { 168 }), -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            self.whole.allocate(width, height, baseline, None);
        }
    }
}

glib::wrapper! {
    pub struct Tile(ObjectSubclass<tile::Tile>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Tile {
    fn new() -> Self {
        glib::Object::new()
    }

    /// Says how long a video is.
    fn lasts(&self, seconds: u32) {
        let length = gtk::Label::builder().label(format!("{}:{:02}", seconds / 60, seconds % 60)).halign(gtk::Align::End).valign(gtk::Align::End).margin_end(6).margin_bottom(6).build();
        length.add_css_class("length");
        length.add_css_class("caption");
        self.imp().whole.add_overlay(&length);
    }

    /// Fills itself as soon as the preview is here, also if that has yet to arrive.
    fn show(&self, core: &Core, id: i64) {
        self.imp().shows.set(id);
        let ready = PREVIEWS.with_borrow(|p| p.iter().find(|(i, _)| *i == id).map(|(_, t)| t.clone()));
        self.imp().picture.set_paintable(ready.as_ref());
        if ready.is_some() {
            return;
        }
        let core = core.clone();
        glib::spawn_future_local(glib::clone!(#[weak(rename_to = tile)] self, async move {
            let mut wait = 500;
            while tile.imp().shows.get() == id {
                if let Some(texture) = core.preview(id).await {
                    PREVIEWS.with_borrow_mut(|p| {
                        p.push_back((id, texture.clone()));
                        if p.len() > READY {
                            p.pop_front();
                        }
                    });
                    if tile.imp().shows.get() == id {
                        tile.imp().picture.set_paintable(Some(&texture));
                    }
                    return;
                }
                glib::timeout_future(std::time::Duration::from_millis(wait)).await;
                wait = (wait * 2).min(4_000);
            }
        }));
    }
}

/// The day a picture was taken, as the desktop writes dates.
pub fn day(taken: i64) -> String {
    written(taken, &tr("%-d. %B %Y", "%-d %B %Y"))
}

fn written(taken: i64, how: &str) -> String {
    glib::DateTime::from_unix_utc(taken).and_then(|t| t.format(how)).map(Into::into).unwrap_or_default()
}

fn year(taken: i64) -> Option<i32> {
    glib::DateTime::from_unix_utc(taken).ok().map(|t| t.year())
}

/// Newest first. Those in no album belong to the one of their year.
pub fn pictures(view: &View, album: Option<i64>) -> Vec<PictureView> {
    let of = album.and_then(|id| view.albums.iter().find(|a| a.id == id)).and_then(|a| a.year);
    let inside = |block: Option<i64>, taken: i64| album.is_none() || block == album || block.is_none() && of.is_some() && of == year(taken);
    let mut all: Vec<PictureView> = view.blocks.iter().flat_map(|b| b.pictures.iter().filter(|p| inside(b.album, p.taken))).map(copy).collect();
    all.sort_by_key(|p| (std::cmp::Reverse(p.taken), p.id));
    all
}

pub fn copy(p: &PictureView) -> PictureView {
    PictureView { id: p.id, taken: p.taken, by: p.by.clone(), may_delete: p.may_delete, width: p.width, height: p.height, bytes: p.bytes, video_seconds: p.video_seconds, mime: p.mime.clone(), comments: p.comments, new: p.new, said: None }
}

/// One day or month with its pictures.
#[derive(Clone, PartialEq)]
struct Part {
    title: String,
    /// In an album: the day, or none for the album as a whole.
    about: Option<(i64, Option<i32>, Words)>,
    pictures: Vec<Small>,
}

#[derive(Clone, PartialEq)]
struct Small {
    id: i64,
    taken: i64,
    seconds: Option<u32>,
}

#[derive(Clone, PartialEq)]
enum Row {
    Head { title: String, about: Option<(i64, Option<i32>, Words)> },
    /// The number says how many fit side by side.
    Pictures(Vec<Small>, usize),
}

/// What an original is called outside: the time it was taken, and the ending for its kind.
pub fn file_name(picture: &PictureView) -> (String, &str) {
    let end = match picture.mime.as_str() { "image/jpeg" => "jpg", "video/quicktime" => "mov", "video/x-matroska" => "mkv", other => other.split('/').next_back().unwrap_or("bin") };
    (glib::DateTime::from_unix_utc(picture.taken).and_then(|t| t.format("%Y-%m-%d %H.%M.%S")).unwrap_or_default().into(), end)
}

const A_DAY: i64 = 86_400;

fn plain(text: &str) -> String {
    glib::normalize(text.to_lowercase(), glib::NormalizeMode::Default).chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect()
}

/// Every word has to match the album, its texts, the person or the month.
fn find(view: &View, all: &mut Vec<PictureView>, query: &str) {
    let query = plain(query);
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.is_empty() {
        return;
    }
    let of: HashMap<i64, &AlbumView> = view.blocks.iter().filter_map(|b| Some((b, view.albums.iter().find(|a| Some(a.id) == b.album)?))).flat_map(|(b, a)| b.pictures.iter().map(move |p| (p.id, a))).collect();
    let mut known: HashMap<(i64, i64, String, bool), bool> = HashMap::new();
    all.retain(|p| {
        let album = of.get(&p.id).copied().or_else(|| view.albums.iter().find(|a| a.year.is_some() && a.year == year(p.taken)));
        let day = p.taken.div_euclid(A_DAY);
        *known.entry((album.map_or(0, |a| a.id), day, p.by.clone(), p.video_seconds.is_some())).or_insert_with(|| {
            let mut about = vec![p.by.clone(), written(p.taken, "%-d. %B %Y")];
            if let Some(album) = album {
                about.extend([album.title.clone(), texts::of(album, None).text, texts::of(album, Some(day as i32)).text]);
            }
            if p.video_seconds.is_some() {
                about.push("video".into());
            }
            let about = plain(&about.join(" "));
            words.iter().all(|w| about.contains(w))
        })
    });
}

/// All pictures, or those of one album.
pub struct Gallery {
    whole: adw::ToolbarView,
    faces: gtk::Stack,
    /// Several pictures at once: the switch, what is chosen, and the signs on them.
    pub choose: gtk::ToggleButton,
    chosen: RefCell<HashSet<i64>>,
    signs: RefCell<HashMap<i64, glib::WeakRef<gtk::Image>>>,
    count: gtk::Label,
    actions: gio::SimpleActionGroup,
    /// The album being shown.
    album: Cell<Option<i64>>,
    list: gtk::ListView,
    /// What is to be seen, row by row.
    rows: gio::ListStore,
    now: RefCell<Vec<Row>>,
    parts: RefCell<Vec<Part>>,
    columns: Cell<usize>,
    /// The pictures in the same order, to leaf through.
    store: gio::ListStore,
    ids: RefCell<Vec<i64>>,
    pub query: RefCell<String>,
}

/// Changes only what is different, so that everything else stays where it is.
fn exchange<T: PartialEq + Clone + 'static>(store: &gio::ListStore, old: &[T], new: &[T], item: impl Fn(usize) -> glib::BoxedAnyObject) {
    let same = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let tail = old[same..].iter().rev().zip(new[same..].iter().rev()).take_while(|(a, b)| a == b).count();
    let fresh: Vec<glib::BoxedAnyObject> = (same..new.len() - tail).map(item).collect();
    if !fresh.is_empty() || old.len() != new.len() {
        store.splice(same as u32, (old.len() - same - tail) as u32, &fresh);
    }
}

impl Gallery {
    pub fn new() -> Rc<Self> {
        let (store, rows) = (gio::ListStore::new::<glib::BoxedAnyObject>(), gio::ListStore::new::<glib::BoxedAnyObject>());
        let list = gtk::ListView::builder().model(&gtk::NoSelection::new(Some(rows.clone()))).tab_behavior(gtk::ListTabBehavior::Item).build();
        list.add_css_class("rows");
        let empty = adw::StatusPage::builder().icon_name("image-x-generic-symbolic").title(tr("Noch leer", "Still Empty"))
            .description(tr("Zieh Bilder oder Videos hierher oder öffne sie mit dem Plus.", "Drag pictures or videos here or open them with the plus.")).build();
        let nothing = adw::StatusPage::builder().icon_name("system-search-symbolic").title(tr("Nichts gefunden", "No Results Found")).description(tr("Such nach Album, Monat oder Person.", "Search for an album, a month or a person.")).build();
        let scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&list).build();
        let faces = gtk::Stack::new();
        faces.add_named(&empty, Some("empty"));
        faces.add_named(&nothing, Some("nothing"));
        faces.add_named(&scroll, Some("grid"));
        let choose = gtk::ToggleButton::builder().icon_name("selection-mode-symbolic").tooltip_text(tr("Auswählen", "Select")).build();
        let count = gtk::Label::builder().ellipsize(gtk::pango::EllipsizeMode::End).build();
        let bar = gtk::ActionBar::new();
        bar.set_center_widget(Some(&count));
        let button = |icon: &str, tip: String, action: &str| gtk::Button::builder().icon_name(icon).tooltip_text(tip).action_name(action).build();
        bar.pack_start(&button("document-save-symbolic", tr("Exportieren", "Export"), "chosen.export"));
        bar.pack_start(&button("folder-symbolic", tr("In Album", "Into Album"), "chosen.move"));
        bar.pack_end(&button("user-trash-symbolic", tr("Für alle löschen", "Delete for Everybody"), "chosen.delete"));
        let whole = adw::ToolbarView::builder().content(&faces).reveal_bottom_bars(false).build();
        whole.add_bottom_bar(&bar);
        choose.bind_property("active", &whole, "reveal-bottom-bars").sync_create().build();
        let gallery = Rc::new(Self { whole, choose, chosen: RefCell::default(), signs: RefCell::default(), count, actions: gio::SimpleActionGroup::new(), album: Cell::default(), faces, list, rows, now: RefCell::default(), parts: RefCell::default(), columns: Cell::new(6), store, ids: RefCell::default(), query: RefCell::default() });
        scroll.hadjustment().connect_page_size_notify(glib::clone!(#[weak] gallery, move |room| {
            let columns = ((room.page_size() / 140.) as usize).clamp(3, 12);
            if gallery.columns.replace(columns) != columns {
                // Not while everything is getting its place.
                glib::idle_add_local_once(glib::clone!(#[weak] gallery, move || gallery.lay()));
            }
        }));
        gallery.choose.connect_active_notify(glib::clone!(#[weak] gallery, move |_| {
            gallery.chosen.borrow_mut().clear();
            gallery.mark();
        }));
        gallery
    }

    pub fn widget(&self) -> &adw::ToolbarView {
        &self.whole
    }

    /// Shows what is chosen, and how many.
    fn mark(&self) {
        let (chosen, on) = (self.chosen.borrow(), self.choose.is_active());
        self.signs.borrow_mut().retain(|id, sign| {
            let Some(sign) = sign.upgrade() else { return false };
            let yes = chosen.contains(id);
            sign.set_visible(on);
            sign.set_icon_name(yes.then_some("object-select-symbolic"));
            if yes { sign.add_css_class("chosen") } else { sign.remove_css_class("chosen") }
            if let Some(button) = sign.ancestor(gtk::Button::static_type()) {
                if on {
                    button.update_state(&[gtk::accessible::State::Pressed(if yes { gtk::AccessibleTristate::True } else { gtk::AccessibleTristate::False })]);
                } else {
                    button.reset_state(gtk::AccessibleState::Pressed);
                }
            }
            true
        });
        self.count.set_label(&match chosen.len() {
            0 => String::new(),
            1 => format!("1 {}", tr("Bild", "picture")),
            n => format!("{n} {}", tr("Bilder", "pictures")),
        });
        // Only if every single one may be deleted.
        let pictures = self.picked(&chosen);
        for (name, may) in [("export", true), ("move", true), ("delete", pictures.iter().all(|p| p.may_delete))] {
            if let Some(action) = self.actions.lookup_action(name).and_downcast::<gio::SimpleAction>() {
                action.set_enabled(may && !pictures.is_empty());
            }
        }
    }

    fn picked(&self, chosen: &HashSet<i64>) -> Vec<PictureView> {
        self.store.iter::<glib::BoxedAnyObject>().flatten().filter_map(|p| {
            let p = p.borrow::<PictureView>();
            chosen.contains(&p.id).then(|| copy(&p))
        }).collect()
    }

    fn act(self: &Rc<Self>, shown: &Rc<Shown>, name: &str, what: fn(Rc<Self>, Rc<Shown>, Vec<PictureView>)) {
        let action = gio::SimpleAction::new(name, None);
        action.connect_activate(glib::clone!(#[weak(rename_to = gallery)] self, #[weak] shown, move |_, _| {
            let pictures = gallery.picked(&gallery.chosen.borrow());
            what(gallery, shown, pictures);
        }));
        self.actions.add_action(&action);
    }

    pub fn show(self: &Rc<Self>, shown: &Rc<Shown>, view: &View, album: Option<i64>) {
        self.album.set(album);
        if self.list.factory().is_none() {
            self.connect(shown);
        }
        let mut all = pictures(view, album);
        if album.is_some() {
            // An album is read from the front.
            all.sort_by_key(|p| (p.taken, p.id));
        }
        let query = self.query.borrow().trim().to_string();
        find(view, &mut all, &query);
        let ids: Vec<i64> = all.iter().map(|p| p.id).collect();
        let old = self.ids.replace(ids.clone());
        exchange(&self.store, &old, &ids, |i| glib::BoxedAnyObject::new(copy(&all[i])));
        // What is no longer here cannot stay chosen.
        self.chosen.borrow_mut().retain(|id| ids.contains(id));
        self.choose.set_sensitive(!ids.is_empty() && matches!(view.place, Where::Inside));
        if !self.choose.is_sensitive() {
            self.choose.set_active(false);
        }

        let album = album.and_then(|id| view.albums.iter().find(|a| a.id == id));
        let mut parts: Vec<Part> = album.map(|a| Part { title: String::new(), about: Some((a.id, None, texts::of(a, None))), pictures: vec![] }).into_iter().collect();
        for p in &all {
            let title = written(p.taken, &if album.is_some() { tr("%A, %-d. %B %Y", "%A, %-d %B %Y") } else { "%B %Y".into() });
            if parts.last().is_none_or(|l| l.title != title) {
                let day = p.taken.div_euclid(A_DAY) as i32;
                parts.push(Part { title, about: album.map(|a| (a.id, Some(day), texts::of(a, Some(day)))), pictures: vec![] });
            }
            parts.last_mut().expect("just put in").pictures.push(Small { id: p.id, taken: p.taken, seconds: p.video_seconds });
        }
        if *self.parts.borrow() != parts {
            self.parts.replace(parts);
            self.lay();
        }
        self.mark();
        self.faces.set_visible_child_name(if !ids.is_empty() { "grid" } else if query.is_empty() { "empty" } else { "nothing" });
    }

    fn lay(&self) {
        let columns = self.columns.get();
        let rows: Vec<Row> = self.parts.borrow().iter().flat_map(|p| {
            [Row::Head { title: p.title.clone(), about: p.about.clone() }].into_iter().chain(p.pictures.chunks(columns).map(|c| Row::Pictures(c.to_vec(), columns))).collect::<Vec<_>>()
        }).collect();
        let old = self.now.replace(rows.clone());
        exchange(&self.rows, &old, &rows, |i| glib::BoxedAnyObject::new(rows[i].clone()));
    }

    fn connect(self: &Rc<Self>, shown: &Rc<Shown>) {
        let factory = gtk::SignalListItemFactory::new();
        factory.connect_setup(|_, item| {
            let item = item.downcast_ref::<gtk::ListItem>().expect("a list item");
            item.set_activatable(false);
            item.set_focusable(false);
        });
        factory.connect_bind(glib::clone!(#[weak(rename_to = gallery)] self, #[weak] shown, move |_, item| {
            let item = item.downcast_ref::<gtk::ListItem>().expect("a list item");
            let Some(row) = item.item().and_downcast::<glib::BoxedAnyObject>() else { return };
            let child = match &*row.borrow::<Row>() {
                Row::Head { title, about } => head(&shown, title, about.as_ref()),
                Row::Pictures(pictures, columns) => gallery.row(&shown, pictures, *columns),
            };
            item.set_child(Some(&child));
            if gallery.choose.is_active() {
                gallery.mark();
            }
        }));
        factory.connect_unbind(|_, item| item.downcast_ref::<gtk::ListItem>().expect("a list item").set_child(gtk::Widget::NONE));
        self.list.set_factory(Some(&factory));
        self.act(shown, "export", |gallery, shown, pictures| {
            gallery.choose.set_active(false);
            glib::spawn_future_local(async move { deeds::export(&shown, pictures).await });
        });
        self.act(shown, "move", |gallery, shown, pictures| {
            let (ids, from) = (pictures.iter().map(|p| p.id).collect(), gallery.album.get());
            // From the timeline they may come out of several albums, so all are offered.
            deeds::move_to(&shown, ids, from, move || gallery.choose.set_active(false));
        });
        self.act(shown, "delete", |gallery, shown, pictures| {
            glib::spawn_future_local(async move {
                if deeds::delete(&shown, &pictures).await {
                    gallery.choose.set_active(false);
                }
            });
        });
        self.whole.insert_action_group("chosen", Some(&self.actions));
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed(glib::clone!(#[weak(rename_to = gallery)] self, #[upgrade_or] glib::Propagation::Proceed, move |_, key, _, _| {
            if !gallery.choose.is_active() {
                return glib::Propagation::Proceed;
            }
            match key {
                gdk::Key::Escape => gallery.choose.set_active(false),
                gdk::Key::Delete => gallery.actions.activate_action("delete", None),
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        }));
        self.whole.add_controller(keys);
    }

    fn toggle(&self, id: i64) {
        {
            let mut chosen = self.chosen.borrow_mut();
            if !chosen.remove(&id) {
                chosen.insert(id);
            }
        }
        self.mark();
    }

    fn row(self: &Rc<Self>, shown: &Rc<Shown>, pictures: &[Small], columns: usize) -> gtk::Box {
        let row = gtk::Box::builder().spacing(6).homogeneous(true).build();
        for picture in pictures {
            let (tile, id) = (Tile::new(), picture.id);
            tile.show(&shown.core, id);
            if let Some(seconds) = picture.seconds {
                tile.lasts(seconds);
            }
            let button = gtk::Button::builder().child(&tile).build();
            button.add_css_class("flat");
            button.add_css_class("tile");
            let what = if picture.seconds.is_some() { tr("Video", "Video") } else { tr("Foto", "Photo") };
            button.update_property(&[gtk::accessible::Property::Label(&format!("{what}, {}", day(picture.taken)))]);
            let sign = gtk::Image::builder().halign(gtk::Align::End).valign(gtk::Align::Start).margin_top(6).margin_end(6).visible(false).build();
            sign.add_css_class("sign");
            tile.imp().whole.add_overlay(&sign);
            self.signs.borrow_mut().insert(id, sign.downgrade());
            // With Ctrl or the other button one begins to choose, as in the file manager.
            let begin = gtk::GestureClick::builder().button(0).propagation_phase(gtk::PropagationPhase::Capture).build();
            begin.connect_pressed(glib::clone!(#[weak(rename_to = gallery)] self, move |click, _, _, _| {
                let ctrl = click.current_event_state().contains(gdk::ModifierType::CONTROL_MASK);
                if gallery.choose.is_sensitive() && (click.current_button() == gdk::BUTTON_SECONDARY || click.current_button() == gdk::BUTTON_PRIMARY && ctrl) {
                    click.set_state(gtk::EventSequenceState::Claimed);
                    gallery.choose.set_active(true);
                    gallery.toggle(id);
                }
            }));
            button.add_controller(begin);
            button.connect_clicked(glib::clone!(#[weak(rename_to = gallery)] self, #[weak] shown, move |_| {
                if gallery.choose.is_active() {
                    return gallery.toggle(id);
                }
                let at = gallery.ids.borrow().iter().position(|i| *i == id);
                if let Some(at) = at {
                    Viewer::open(&shown, &gallery.store, at as u32);
                }
            }));
            row.append(&button);
        }
        for _ in pictures.len()..columns {
            row.append(&gtk::Box::new(gtk::Orientation::Horizontal, 0));
        }
        row
    }
}

fn head(shown: &Rc<Shown>, title: &str, about: Option<&(i64, Option<i32>, Words)>) -> gtk::Box {
    let whole = gtk::Box::builder().orientation(gtk::Orientation::Vertical).margin_top(if title.is_empty() { 0 } else { 12 }).margin_bottom(6).build();
    let name = gtk::Label::builder().label(title).xalign(0.).hexpand(true).wrap(true).accessible_role(gtk::AccessibleRole::Heading).build();
    name.add_css_class("title-4");
    let Some((album, day, words)) = about else {
        whole.append(&name);
        return whole;
    };
    let lines = texts::lines(shown, *album, *day, words);
    lines.set_hexpand(true);
    let what = if day.is_some() { title.to_string() } else { tr("Text zum Album", "Text for the Album") };
    let top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    if day.is_some() {
        top.append(&name);
        top.append(&texts::edit(*album, *day, &what, words, shown));
        whole.append(&top);
        whole.append(&lines);
    } else if words.text.is_empty() {
        let button = gtk::Button::builder().label(tr("Text schreiben", "Write Text")).halign(gtk::Align::Start).build();
        let album = *album;
        button.connect_clicked(glib::clone!(#[weak] shown, move |_| texts::write(&shown, album, None, &what, String::new())));
        whole.append(&button);
        whole.append(&lines);
    } else {
        top.append(&lines);
        top.append(&texts::edit(*album, None, &what, words, shown));
        whole.append(&top);
    }
    whole
}

/// One picture in full, with its neighbours beside it.
struct Viewer {
    shown: Rc<Shown>,
    store: gio::ListStore,
    at: Cell<u32>,
    picture: Zoom,
    faces: gtk::Stack,
    title: adw::WindowTitle,
    back: gtk::Button,
    next: gtk::Button,
    film: RefCell<Option<Film>>,
    screen: gtk::Picture,
    controls: gtk::MediaControls,
    save: gtk::Button,
    talk: Rc<Talk>,
    /// The picture that is open, wherever it moves in the list.
    open: Cell<i64>,
    actions: gio::SimpleActionGroup,
}

fn arrow(icon: &str, tip: &str, side: gtk::Align) -> gtk::Button {
    let button = gtk::Button::builder().icon_name(icon).tooltip_text(tip).halign(side).valign(gtk::Align::Center).margin_start(12).margin_end(12).build();
    button.add_css_class("circular");
    button.add_css_class("osd");
    button
}

impl Viewer {
    fn open(shown: &Rc<Shown>, store: &gio::ListStore, at: u32) {
        let picture = Zoom::new();
        let faces = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).transition_duration(150).build();
        faces.add_named(&adw::Spinner::builder().width_request(48).height_request(48).halign(gtk::Align::Center).valign(gtk::Align::Center).build(), Some("wait"));
        faces.add_named(&picture, Some("picture"));
        let screen = gtk::Picture::builder().content_fit(gtk::ContentFit::Contain).build();
        let controls = gtk::MediaControls::builder().valign(gtk::Align::End).halign(gtk::Align::Center).width_request(320).margin_bottom(12).margin_start(12).margin_end(12).build();
        controls.add_css_class("osd");
        controls.add_css_class("toolbar");
        let cinema = gtk::Overlay::builder().child(&screen).build();
        cinema.add_overlay(&controls);
        faces.add_named(&cinema, Some("film"));
        faces.add_named(&adw::StatusPage::builder().icon_name("image-missing-symbolic").title(tr("Hier nicht zu sehen", "Cannot Be Shown Here")).description(tr("Das Original ist da und lässt sich speichern.", "The original is here and can be saved.")).build(), Some("other"));
        let (back, next) = (arrow("go-previous-symbolic", &tr("Voriges Bild", "Previous Picture"), gtk::Align::Start), arrow("go-next-symbolic", &tr("Nächstes Bild", "Next Picture"), gtk::Align::End));
        let over = gtk::Overlay::builder().child(&faces).build();
        over.add_overlay(&back);
        over.add_overlay(&next);
        let (title, header) = (adw::WindowTitle::new("", ""), adw::HeaderBar::new());
        header.set_title_widget(Some(&title));
        let save = gtk::Button::builder().icon_name("document-save-symbolic").tooltip_text(tr("Original speichern", "Save Original")).build();
        let menu = gio::Menu::new();
        let (about, gone) = (gio::Menu::new(), gio::Menu::new());
        about.append(Some(&tr("Info", "Info")), Some("picture.info"));
        about.append(Some(&deeds::asks(tr("Anderes Album", "Other Album"))), Some("picture.move"));
        let cover = gio::MenuItem::new(Some(&tr("Als Titelbild", "Use as Cover")), Some("picture.cover"));
        let delete = gio::MenuItem::new(Some(&deeds::asks(tr("Für alle löschen", "Delete for Everybody"))), Some("picture.delete"));
        // Only what is possible is offered.
        for item in [&cover, &delete] {
            item.set_attribute_value("hidden-when", Some(&"action-disabled".to_variant()));
        }
        about.append_item(&cover);
        gone.append_item(&delete);
        menu.append_section(None, &about);
        menu.append_section(None, &gone);
        header.pack_end(&gtk::MenuButton::builder().icon_name("view-more-symbolic").tooltip_text(tr("Mehr", "More")).menu_model(&menu).build());
        header.pack_end(&save);
        let talk = Talk::new(&shown.core, &shown.window, &shown.toasts);
        over.add_overlay(&talk.stage);
        let side = adw::OverlaySplitView::builder().content(&over).sidebar(&talk.whole).sidebar_position(gtk::PackType::End).show_sidebar(false).min_sidebar_width(340.).max_sidebar_width(460.).sidebar_width_fraction(0.34).build();
        let toggle = gtk::ToggleButton::builder().icon_name("chat-message-new-symbolic").tooltip_text(tr("Kommentare", "Comments")).build();
        toggle.bind_property("active", &side, "show-sidebar").bidirectional().sync_create().build();
        header.pack_end(&toggle);
        let bars = adw::ToolbarView::builder().content(&side).build();
        bars.add_top_bar(&header);
        // Too narrow for both: the comments lie over the picture.
        let fits = adw::BreakpointBin::builder().width_request(360).height_request(200).child(&bars).build();
        let narrow = adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 700sp").expect("valid"));
        narrow.add_setter(&side, "collapsed", Some(&true.to_value()));
        fits.add_breakpoint(narrow);
        let page = adw::NavigationPage::builder().child(&fits).title(tr("Foto", "Photo")).build();

        let viewer = Rc::new(Self { shown: shown.clone(), store: store.clone(), at: Cell::new(at), picture, faces, title, back, next, film: RefCell::default(), screen, controls, save, talk, open: Cell::default(), actions: gio::SimpleActionGroup::new() });
        viewer.act("info", |viewer, picture| deeds::info(&viewer.shown, &picture));
        viewer.act("move", |viewer, picture| {
            let from = viewer.shown.view.borrow().as_ref().and_then(|v| deeds::album_of(v, picture.id).map(|a| a.id));
            deeds::move_to(&viewer.shown, vec![picture.id], from, || {});
        });
        viewer.act("cover", |viewer, picture| {
            glib::spawn_future_local(async move {
                viewer.shown.tell(viewer.shown.core.run(move |a| a.set_cover(picture.id)).await);
                viewer.shown.refresh().await;
                viewer.allow();
            });
        });
        viewer.act("delete", |viewer, picture| { glib::spawn_future_local(async move { deeds::delete(&viewer.shown, &[picture]).await }); });
        page.insert_action_group("picture", Some(&viewer.actions));
        // New pictures may come in before the one that is open.
        store.connect_items_changed(glib::clone!(#[weak] viewer, move |_, from, gone, new| viewer.shifted(from, gone, new)));
        let click = gtk::GestureClick::new();
        click.connect_released(glib::clone!(#[weak] viewer, move |_, _, _, _| viewer.pause_or_play()));
        viewer.screen.add_controller(click);
        viewer.back.connect_clicked(glib::clone!(#[weak] viewer, move |_| viewer.turn(-1)));
        viewer.next.connect_clicked(glib::clone!(#[weak] viewer, move |_| viewer.turn(1)));
        viewer.save.connect_clicked(glib::clone!(#[weak] viewer, move |_| { glib::spawn_future_local(async move { viewer.keep().await }); }));
        // What others say meanwhile appears by itself.
        glib::spawn_future_local({
            let viewer = Rc::downgrade(&viewer);
            async move {
                while let Some(viewer) = viewer.upgrade() {
                    viewer.listen().await;
                    drop(viewer);
                    glib::timeout_future_seconds(2).await;
                }
            }
        });
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        // Holds the viewer for as long as its page lives.
        keys.connect_key_pressed(glib::clone!(#[strong] viewer, #[weak] bars, #[upgrade_or] glib::Propagation::Proceed, move |_, key, _, held| {
            let window = &viewer.shown.window;
            // While somebody writes, the arrows belong to the text.
            if viewer.talk.entry.has_focus() || viewer.talk.entry.focus_child().is_some() {
                return glib::Propagation::Proceed;
            }
            if held.contains(gdk::ModifierType::CONTROL_MASK) {
                match key {
                    gdk::Key::plus | gdk::Key::equal | gdk::Key::KP_Add => viewer.picture.step(1.),
                    gdk::Key::minus | gdk::Key::KP_Subtract => viewer.picture.step(-1.),
                    gdk::Key::_0 | gdk::Key::KP_0 => viewer.picture.step(0.),
                    _ => return glib::Propagation::Proceed,
                }
                return glib::Propagation::Stop;
            }
            match key {
                gdk::Key::Left => viewer.turn(-1),
                gdk::Key::Right => viewer.turn(1),
                gdk::Key::Delete => viewer.actions.activate_action("delete", None),
                gdk::Key::space if viewer.film.borrow().is_some() => viewer.pause_or_play(),
                gdk::Key::F11 => {
                    window.set_fullscreened(!window.is_fullscreen());
                    bars.set_reveal_top_bars(!window.is_fullscreen());
                }
                gdk::Key::Escape if window.is_fullscreen() => {
                    window.unfullscreen();
                    bars.set_reveal_top_bars(true);
                }
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        }));
        page.add_controller(keys);
        let window = shown.window.clone();
        page.connect_hidden(glib::clone!(#[weak] viewer, move |_| {
            viewer.stop();
            window.unfullscreen();
        }));
        viewer.load();
        shown.pages.push(&page);
    }

    fn now(&self) -> Option<PictureView> {
        Some(copy(&self.store.item(self.at.get()).and_downcast::<glib::BoxedAnyObject>()?.borrow::<PictureView>()))
    }

    fn act(self: &Rc<Self>, name: &str, what: fn(Rc<Self>, PictureView)) {
        let action = gio::SimpleAction::new(name, None);
        action.connect_activate(glib::clone!(#[weak(rename_to = viewer)] self, move |_, _| {
            if let Some(picture) = viewer.now() {
                what(viewer, picture);
            }
        }));
        self.actions.add_action(&action);
    }

    /// Who may do what with the picture that is open.
    fn allow(&self) {
        let Some(picture) = self.now() else { return };
        let view = self.shown.view.borrow();
        let inside = view.as_ref().is_some_and(|v| matches!(v.place, Where::Inside));
        let cover = view.as_ref().and_then(|v| deeds::album_of(v, picture.id)).is_some_and(|a| a.cover != Some(picture.id));
        for (name, may) in [("move", inside), ("cover", inside && cover), ("delete", inside && picture.may_delete)] {
            if let Some(action) = self.actions.lookup_action(name).and_downcast::<gio::SimpleAction>() {
                action.set_enabled(may);
            }
        }
    }

    /// The list has changed. Stays with the picture; if that is gone, its neighbour takes the place.
    fn shifted(self: &Rc<Self>, from: u32, gone: u32, new: u32) {
        let at = self.at.get();
        if from > at {
            return self.arrows();
        }
        let id = self.open.get();
        let here = (0..self.store.n_items()).find(|i| self.store.item(*i).and_downcast::<glib::BoxedAnyObject>().is_some_and(|p| p.borrow::<PictureView>().id == id));
        if let Some(here) = here {
            self.at.set(here);
            return self.arrows();
        }
        let left = self.store.n_items();
        if left == 0 {
            self.shown.pages.pop();
            return;
        }
        let to = if from + gone <= at { at - gone + new } else { from.max(at.min(from + new)) };
        self.at.set(to.min(left - 1));
        self.load();
    }

    fn arrows(&self) {
        self.back.set_visible(self.at.get() > 0);
        self.next.set_visible(self.at.get() + 1 < self.store.n_items());
    }

    fn pause_or_play(&self) {
        if let Some(film) = &*self.film.borrow() {
            film.set_playing(!film.is_playing());
        }
    }

    fn stop(&self) {
        self.screen.set_paintable(gdk::Paintable::NONE);
        self.controls.set_media_stream(gtk::MediaStream::NONE);
        if let Some(film) = self.film.take() {
            film.close();
        }
    }

    fn turn(self: &Rc<Self>, by: i32) {
        let to = self.at.get() as i32 + by;
        if (0..self.store.n_items() as i32).contains(&to) {
            self.at.set(to as u32);
            self.load();
        }
    }

    fn load(self: &Rc<Self>) {
        let Some(picture) = self.now() else { return };
        self.open.set(picture.id);
        self.allow();
        self.title.set_title(&day(picture.taken));
        self.title.set_subtitle(&picture.by);
        self.arrows();
        self.stop();
        glib::spawn_future_local({
            let viewer = self.clone();
            async move { viewer.listen().await }
        });
        self.save.set_sensitive(false);
        self.faces.set_visible_child_name("wait");
        let viewer = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            loop {
                let Some(core) = viewer.upgrade().map(|v| v.shown.core.clone()) else { return };
                let film = picture.video_seconds.is_some();
                let bytes = if film { core.arrived(picture.id).await.then(|| glib::Bytes::from_static(&[])) } else { core.original(&picture).await };
                // Somebody turned the page meanwhile.
                let Some(viewer) = viewer.upgrade().filter(|v| v.now().is_some_and(|p| p.id == picture.id)) else { return };
                let Some(bytes) = bytes else {
                    drop(viewer);
                    glib::timeout_future_seconds(1).await;
                    continue;
                };
                viewer.save.set_sensitive(true);
                if film {
                    viewer.play(&picture);
                    return;
                }
                let painted = paint(bytes).await;
                if viewer.now().is_some_and(|p| p.id == picture.id) {
                    viewer.faces.set_visible_child_name(if painted.is_some() { "picture" } else { "other" });
                    viewer.picture.set_picture(painted, &format!("{}, {}", day(picture.taken), picture.by));
                }
                return;
            }
        });
    }

    fn play(self: &Rc<Self>, picture: &PictureView) {
        let Ok(film) = Film::open(self.shown.core.album.clone(), picture.id, picture.bytes) else {
            return self.faces.set_visible_child_name("other");
        };
        film.connect_prepared_notify(glib::clone!(#[weak(rename_to = viewer)] self, move |_| viewer.faces.set_visible_child_name("film")));
        film.connect_error_notify(glib::clone!(#[weak(rename_to = viewer)] self, move |film| {
            if film.error().is_some() && viewer.film.borrow().as_ref() == Some(film) {
                viewer.faces.set_visible_child_name("other");
            }
        }));
        self.screen.set_paintable(Some(&film));
        self.screen.set_alternative_text(Some(&format!("{}, {}", day(picture.taken), picture.by)));
        self.controls.set_media_stream(Some(&film));
        self.film.replace(Some(film));
    }

    async fn listen(&self) {
        if let Some(picture) = self.now() {
            self.talk.look(picture.id).await;
        }
    }

    async fn keep(&self) {
        let Some(picture) = self.now() else { return };
        let (name, end) = file_name(&picture);
        let Ok(file) = gtk::FileDialog::builder().initial_name(format!("{name}.{end}")).build().save_future(Some(&self.shown.window)).await else { return };
        if self.shown.tell(self.shown.core.save(&picture, &file).await).is_some() {
            self.shown.toasts.add_toast(adw::Toast::new(&tr("Original gespeichert", "Original saved")));
        }
    }
}

/// An album as it stands among the others.
#[derive(Clone, PartialEq)]
struct Cover {
    id: i64,
    title: String,
    picture: Option<i64>,
    count: usize,
    /// Its size and its face, if it is not on this device.
    away: Option<(u64, Vec<u8>)>,
    leaving: bool,
}

pub struct Albums {
    faces: gtk::Stack,
    flow: gtk::FlowBox,
    /// What is shown now; drawn anew only if it changes.
    now: RefCell<Vec<Cover>>,
}

impl Albums {
    pub fn new() -> Self {
        let flow = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).homogeneous(true).min_children_per_line(2).max_children_per_line(6)
            .column_spacing(12).row_spacing(18).margin_top(18).margin_bottom(18).margin_start(12).margin_end(12).valign(gtk::Align::Start).build();
        let clamp = adw::Clamp::builder().maximum_size(1200).child(&flow).build();
        let faces = gtk::Stack::new();
        faces.add_named(&adw::StatusPage::builder().icon_name("folder-symbolic").title(tr("Noch kein Album", "No Albums Yet")).build(), Some("empty"));
        faces.add_named(&gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&clamp).build(), Some("all"));
        Self { faces, flow, now: RefCell::default() }
    }

    pub fn widget(&self) -> &gtk::Stack {
        &self.faces
    }

    pub fn show(&self, shown: &Rc<Shown>, view: &View) {
        let all: Vec<Cover> = view.albums.iter().filter(|a| a.deleted.is_none()).filter_map(|a| {
            let inside = pictures(view, Some(a.id));
            let title = a.year.map_or_else(|| a.title.clone(), |y| y.to_string());
            let (count, away) = match &a.place {
                Whereabouts::Away { pictures, bytes, cover, .. } => (*pictures as usize, Some((*bytes, cover.clone()))),
                _ => (inside.len(), None),
            };
            (count > 0 || a.year.is_none()).then(|| Cover { id: a.id, title, picture: a.cover.or(inside.first().map(|p| p.id)), count, away, leaving: matches!(a.place, Whereabouts::Leaving) })
        }).collect();
        self.faces.set_visible_child_name(if all.is_empty() { "empty" } else { "all" });
        if *self.now.borrow() == all {
            return;
        }
        self.flow.remove_all();
        for Cover { id, title, picture, count, away, leaving } in &all {
            let tile = Tile::new();
            if let Some((_, face)) = away {
                tile.imp().picture.set_paintable(gdk::Texture::from_bytes(&glib::Bytes::from(face)).ok().as_ref());
                tile.add_css_class("away");
            } else if let Some(picture) = picture {
                tile.show(&shown.core, *picture);
            }
            let name = gtk::Label::builder().label(title).xalign(0.).ellipsize(gtk::pango::EllipsizeMode::End).margin_top(6).build();
            name.add_css_class("heading");
            let number = format!("{count} {}", if *count == 1 { tr("Bild", "picture") } else { tr("Bilder", "pictures") });
            let what = match away {
                Some((bytes, _)) => format!("{} · {}", tr("Laden", "Get It"), glib::format_size(*bytes)),
                None if *leaving => tr("Wird verlassen", "Being Left"),
                None => number,
            };
            let many = gtk::Label::builder().label(what).xalign(0.).ellipsize(gtk::pango::EllipsizeMode::End).build();
            many.add_css_class("dimmed");
            many.add_css_class("caption");
            let whole = gtk::Box::new(gtk::Orientation::Vertical, 0);
            whole.append(&tile);
            whole.append(&name);
            whole.append(&many);
            let button = gtk::Button::builder().child(&whole).build();
            button.add_css_class("flat");
            let (id, title, away) = (*id, title.clone(), away.as_ref().map(|(bytes, _)| *bytes));
            button.connect_clicked(glib::clone!(#[weak] shown, move |_| {
                if let Some(bytes) = away {
                    glib::spawn_future_local(deeds::fetch(shown, id, title.clone(), bytes));
                    return;
                }
                let Some(view) = shown.view.borrow().clone() else { return };
                let inside = Gallery::new();
                inside.show(&shown, &view, Some(id));
                let bars = adw::ToolbarView::builder().content(inside.widget()).build();
                let top = adw::HeaderBar::new();
                let page = adw::NavigationPage::builder().child(&bars).title(&title).build();
                if let Some(more) = deeds::album_menu(&shown, id, &page) {
                    top.pack_end(&more);
                }
                top.pack_end(&gtk::Button::builder().icon_name("list-add-symbolic").tooltip_text(tr("Bilder in dieses Album legen", "Add Pictures to This Album")).action_name("win.add").build());
                top.pack_end(&inside.choose);
                bars.add_top_bar(&top);
                page.connect_shown(glib::clone!(#[weak] shown, move |_| shown.into.set(Some(id))));
                page.connect_hiding(glib::clone!(#[weak] shown, move |_| shown.into.set(None)));
                shown.open.replace(Some((id, inside)));
                shown.pages.push(&page);
            }));
            self.flow.append(&button);
        }
        self.now.replace(all);
    }
}

pub fn new_album(shown: &Rc<Shown>, then: impl Fn(i64) + Clone + 'static) {
    let (dialog, group, done) = crate::start::form(&tr("Neues Album", "New Album"), &tr("Anlegen", "Create"));
    let title = adw::EntryRow::builder().title(tr("Name", "Name")).activates_default(true).build();
    group.add(&title);
    title.connect_changed(glib::clone!(#[weak] done, move |t| done.set_sensitive(!t.text().trim().is_empty())));
    done.connect_clicked(glib::clone!(#[strong] shown, #[weak] dialog, #[weak] title, move |done| {
        done.set_sensitive(false);
        let name = title.text().trim().to_string();
        glib::spawn_future_local(glib::clone!(#[strong] shown, #[strong] dialog, #[strong] then, async move {
            let album = shown.tell(shown.core.run(move |a| a.new_album(name)).await);
            shown.refresh().await;
            dialog.close();
            if let Some(album) = album {
                then(album);
            }
        }));
    }));
    dialog.set_focus(Some(&title));
    dialog.present(Some(&shown.window));
}

/// Deleted pictures. What went together comes back together.
pub fn bin(shown: &Rc<Shown>) {
    let Some(view) = shown.view.borrow().clone() else { return };
    let group = adw::PreferencesGroup::new();
    let page = adw::PreferencesPage::new();
    page.add(&group);
    let empty = adw::StatusPage::builder().icon_name("user-trash-symbolic").title(tr("Der Papierkorb ist leer.", "The bin is empty.")).build();
    let faces = gtk::Stack::builder().focusable(true).build();
    faces.add_child(&page);
    faces.add_child(&empty);
    let admin = view.people.iter().any(|p| p.id == view.me && !matches!(p.role, RoleView::Member));
    let albums: Vec<_> = view.albums.iter().filter_map(|a| Some((a, a.deleted?))).collect();
    let left = Rc::new(Cell::new(view.bin.len() + albums.len()));
    let days = |deleted: i64| tr("Endgültig weg in {} Tagen", "Gone for good in {} days").replace("{}", &(30 - (glib::real_time() / 1000 - deleted).max(0) / 86_400_000).max(0).to_string());
    for (album, deleted) in &albums {
        let row = adw::ActionRow::builder().title(glib::markup_escape_text(&album.title)).subtitle(days(*deleted)).build();
        row.add_prefix(&gtk::Image::from_icon_name("folder-symbolic"));
        // The others see it here, but only an admin can do something about it.
        let back = gtk::Button::builder().label(tr("Zurückholen", "Bring Back")).valign(gtk::Align::Center).visible(admin).build();
        row.add_suffix(&back);
        let id = album.id;
        back.connect_clicked(glib::clone!(#[strong] shown, #[strong] left, #[weak] row, #[weak] group, #[weak] faces, #[weak] empty, move |back| {
            // The button is about to go; without this, Esc and typing would reach the window behind.
            faces.grab_focus();
            back.set_sensitive(false);
            let back = back.clone();
            glib::spawn_future_local(glib::clone!(#[strong] shown, #[strong] left, async move {
                if shown.tell(shown.core.run(move |a| a.restore_album(id)).await).is_none() {
                    return back.set_sensitive(true);
                }
                group.remove(&row);
                left.set(left.get() - 1);
                if left.get() == 0 {
                    faces.set_visible_child(&empty);
                }
                shown.refresh().await;
            }));
        }));
        group.add(&row);
    }
    for binned in &view.bin {
        let title = match binned.pictures.as_slice() {
            [one] => day(one.taken),
            all => format!("{} {}", all.len(), tr("Bilder", "pictures")),
        };
        let row = adw::ActionRow::builder().title(title).subtitle(days(binned.deleted)).build();
        let face = gtk::Picture::builder().content_fit(gtk::ContentFit::Cover).width_request(48).height_request(48).margin_top(6).margin_bottom(6).overflow(gtk::Overflow::Hidden).css_classes(["card"]).build();
        row.add_prefix(&face);
        let (core, first) = (shown.core.clone(), binned.pictures[0].id);
        glib::spawn_future_local(async move { face.set_paintable(core.preview(first).await.as_ref()) });
        let back = gtk::Button::builder().label(tr("Zurückholen", "Bring Back")).valign(gtk::Align::Center).build();
        row.add_suffix(&back);
        let all: Vec<i64> = binned.pictures.iter().map(|p| p.id).collect();
        back.connect_clicked(glib::clone!(#[strong] shown, #[strong] left, #[weak] row, #[weak] group, #[weak] faces, #[weak] empty, move |back| {
            // The button is about to go; without this, Esc and typing would reach the window behind.
            faces.grab_focus();
            back.set_sensitive(false);
            let (back, all) = (back.clone(), all.clone());
            glib::spawn_future_local(glib::clone!(#[strong] shown, #[strong] left, async move {
                if shown.tell(shown.core.run(move |a| all.into_iter().try_for_each(|p| a.restore(p))).await).is_none() {
                    return back.set_sensitive(true);
                }
                group.remove(&row);
                left.set(left.get() - 1);
                if left.get() == 0 {
                    faces.set_visible_child(&empty);
                }
                shown.refresh().await;
            }));
        }));
        group.add(&row);
    }
    if left.get() == 0 {
        faces.set_visible_child(&empty);
    }
    let body = adw::ToolbarView::builder().content(&faces).build();
    body.add_top_bar(&adw::HeaderBar::new());
    adw::Dialog::builder().title(tr("Papierkorb", "Bin")).content_width(460).content_height(480).child(&body).build().present(Some(&shown.window));
}
