//! The window, and which of its faces is shown.

use crate::core::{Core, Result};
use crate::{gallery, people, start, tr};
use adw::prelude::*;
use family_album_node::{View, Where};
use gtk::{gdk, gio, glib};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;

/// As many colours as style.css knows.
const SHADES: u32 = 6;

pub struct Shown {
    pub core: Core,
    pub window: adw::ApplicationWindow,
    pub toasts: adw::ToastOverlay,
    pub pages: adw::NavigationView,
    pub view: RefCell<Option<Rc<View>>>,
    faces: gtk::Stack,
    welcome: start::Start,
    photos: Rc<gallery::Gallery>,
    stack: adw::ViewStack,
    /// Leads to the other families, if there are any.
    others: gtk::MenuButton,
    family: gtk::Label,
    narrow: adw::Breakpoint,
    /// Carries the colour of the family.
    main: adw::ToolbarView,
    /// Says that the head is ending this family.
    ending: adw::Banner,
    found: gtk::SearchEntry,
    albums: gallery::Albums,
    people: people::People,
    asks: RefCell<Vec<i64>>,
    /// What has been told outside the window already. None before the first look.
    told: RefCell<Option<HashSet<i64>>>,
    /// The album that is open; new pictures go there.
    pub into: Cell<Option<i64>>,
    pub open: RefCell<Option<(i64, Rc<gallery::Gallery>)>>,
}

impl Shown {
    /// Says what went wrong, or goes on.
    pub fn tell<T>(&self, result: Result<T>) -> Option<T> {
        result.map_err(|why| self.toasts.add_toast(adw::Toast::new(&why))).ok()
    }

    pub async fn refresh(self: &Rc<Self>) {
        let Some(view) = self.tell(self.core.view().await) else { return };
        let view = Rc::new(view);
        let before = self.view.replace(Some(view.clone()));
        if before.is_some_and(|b| b.id != view.id) {
            // Nothing of one family stays open over another.
            self.open.replace(None);
            self.into.set(None);
            self.pages.pop_to_tag("main");
            self.found.set_text("");
        }
        self.families(&view);
        if let Where::Inside | Where::Removed = view.place {
            self.photos.show(self, &view, None);
            self.albums.show(self, &view);
            let open = self.open.borrow().clone();
            if let Some((id, inside)) = open {
                inside.show(self, &view, Some(id));
            }
            self.people.show(self, &view);
            self.faces.set_visible_child_name("family");
            self.ask(&view);
            self.notify(&view);
        } else {
            self.welcome.show(&view.place);
            self.faces.set_visible_child_name("start");
        }
        let add = self.window.lookup_action("add").and_downcast::<gio::SimpleAction>().expect("added below");
        add.set_enabled(matches!(view.place, Where::Inside));
    }

    /// Somebody stands at the door. Comes over whatever is open, once for each.
    fn ask(self: &Rc<Self>, view: &View) {
        for (family, asking) in view.families.iter().flat_map(|f| f.asking.iter().map(move |a| (f, a))) {
            if !self.asks.borrow().contains(&asking.id) {
                self.asks.borrow_mut().push(asking.id);
                people::let_in(self, asking, &family.name);
            }
        }
    }

    fn families(&self, view: &View) {
        let several = view.families.len() > 1;
        self.others.set_visible(several);
        self.family.set_text(&view.family);
        // With a name beside it the switcher needs more room.
        self.narrow.set_condition(Some(&adw::BreakpointCondition::parse(if several { "max-width: 820sp" } else { "max-width: 550sp" }).expect("valid")));
        let here = view.families.iter().find(|f| f.id == view.id);
        for n in 0..SHADES {
            self.main.remove_css_class(&format!("family-{n}"));
        }
        if let Some(family) = here.filter(|_| several) {
            self.main.add_css_class(&format!("family-{}", family.shade % SHADES));
        }
        let ends = here.and_then(|f| f.ends);
        self.ending.set_revealed(ends.is_some());
        if let Some(days) = ends {
            self.ending.set_title(&tr("«{0}» wird in {1} Tagen für alle gelöscht. Sichere, was du behalten willst.", "“{0}” will be deleted for everybody in {1} days. Save what you want to keep.").replace("{0}", &glib::markup_escape_text(&view.family)).replace("{1}", &days.to_string()));
        }
        if let Some(action) = self.window.lookup_action("bin").and_downcast::<gio::SimpleAction>() {
            action.set_enabled(!view.bin.is_empty() || view.albums.iter().any(|a| a.deleted.is_some()));
        }
        let menu = gio::Menu::new();
        let mut news = false;
        for family in &view.families {
            let new = family.id != view.id && (family.fresh || family.news || !family.asking.is_empty());
            news |= new;
            let what = if family.spent { Some(tr("Einladung nicht mehr gültig", "invitation no longer valid")) } else if family.waiting { Some(tr("wartet auf Bestätigung", "waits for confirmation")) } else if family.ends.is_some() && family.leaving { Some(tr("wird gelöscht", "being deleted")) } else if family.leaving { Some(tr("wird verlassen", "being left")) } else { new.then(|| tr("Neues", "news")) };
            // An underscore in a menu would become a shortcut.
            let label = [Some(family.name.replace('_', "__")), what].into_iter().flatten().collect::<Vec<_>>().join(" · ");
            let item = gio::MenuItem::new(Some(&label), None);
            item.set_action_and_target_value(Some(if family.leaving { "win.return" } else if family.waiting { "win.withdraw" } else { "win.family" }), Some(&family.id.to_variant()));
            menu.append_item(&item);
        }
        self.others.set_menu_model(Some(&menu));
        let page = self.stack.page(self.people.widget());
        page.set_needs_attention(news);
        if let Some(action) = self.window.lookup_action("family").and_downcast::<gio::SimpleAction>() {
            action.set_state(&view.id.to_variant());
        }
    }

    fn switch(self: &Rc<Self>, family: i64) {
        glib::spawn_future_local(glib::clone!(#[strong(rename_to = shown)] self, async move {
            shown.tell(shown.core.run(move |a| a.switch_to(family)).await);
            shown.refresh().await;
        }));
    }

    /// On the way out of a family: back, or gone at once.
    fn back(self: &Rc<Self>, family: i64) {
        let Some(view) = self.view.borrow().clone() else { return };
        let Some(f) = view.families.iter().find(|f| f.id == family) else { return };
        let why = match (f.ends, f.only_here) {
            (Some(days), _) => tr("In {} Tagen ist sie bei allen weg.", "Gone for everybody in {} days.").replace("{}", &days.to_string()),
            (None, 0) => tr("Im Hintergrund läuft es weiter, bis die anderen es wissen und alle Bilder haben. Dann löscht sich hier alles von selbst.", "It goes on in the background until the others know and have all pictures. Then everything here deletes itself."),
            (None, n) => tr("Im Hintergrund läuft es weiter, bis die anderen alle Bilder haben. {} hat sonst noch niemand, sie gingen jetzt verloren.", "It goes on in the background until the others have all pictures. Nobody else has {} of them yet, they would be lost now.").replace("{}", &n.to_string()),
        };
        let dialog = adw::AlertDialog::new(Some(&f.name), Some(&why));
        dialog.add_responses(&[("later", &tr("Schliessen", "Close")), ("gone", &tr("Hier sofort löschen", "Delete from Here Now")), ("stay", &tr("Familie behalten", "Keep the Family"))]);
        dialog.set_response_appearance("gone", adw::ResponseAppearance::Destructive);
        dialog.set_close_response("later");
        glib::spawn_future_local(glib::clone!(#[strong(rename_to = shown)] self, async move {
            match dialog.choose_future(Some(&shown.window)).await.as_str() {
                "gone" => { shown.tell(shown.core.run(move |a| a.forget(family)).await); }
                "stay" => { shown.tell(shown.core.run(move |a| a.stay(family)).await); }
                _ => return,
            }
            shown.refresh().await;
        }));
    }

    /// Takes back the wish to join.
    fn withdraw(self: &Rc<Self>, family: i64) {
        let Some(name) = self.view.borrow().as_ref().and_then(|v| v.families.iter().find(|f| f.id == family).map(|f| f.name.clone())) else { return };
        let dialog = adw::AlertDialog::new(Some(&tr("Anfrage zurückziehen?", "Withdraw the Request?")), Some(&tr("Dann kommst du nicht zu «{}».", "You will then not join “{}”.").replace("{}", &name)));
        dialog.add_responses(&[("no", &tr("Abbrechen", "Cancel")), ("yes", &tr("Zurückziehen", "Withdraw"))]);
        dialog.set_response_appearance("yes", adw::ResponseAppearance::Destructive);
        glib::spawn_future_local(glib::clone!(#[strong(rename_to = shown)] self, async move {
            if dialog.choose_future(Some(&shown.window)).await == "yes" {
                shown.tell(shown.core.run(move |a| a.forget(family)).await);
                shown.refresh().await;
            }
        }));
    }

    /// Tells the desktop who waits and who wrote, unless somebody is looking at the window.
    fn notify(&self, view: &View) {
        let asking = view.families.iter().flat_map(|f| f.asking.iter().map(move |a| (a.id, if a.own { tr("«{}» hinzufügen?", "Add “{}”?") } else { tr("{} will dazu", "{} wants to join") }.replace("{}", &a.name), f.name.clone())));
        let said = view.families.iter().flat_map(|f| &f.said).map(|s| (s.id, s.by.clone(), s.text.clone()));
        let all: Vec<_> = asking.chain(said).collect();
        let ids: HashSet<i64> = all.iter().map(|(id, ..)| *id).collect();
        let Some(told) = self.told.replace(Some(ids)) else { return };
        let Some(app) = self.window.application().filter(|_| !self.window.is_active()) else { return };
        for (id, title, body) in all.iter().filter(|(id, ..)| !told.contains(id)) {
            let note = gio::Notification::new(title);
            note.set_body(Some(body));
            app.send_notification(Some(&id.to_string()), &note);
        }
    }

    pub async fn add(self: &Rc<Self>, files: Vec<PathBuf>) {
        let Some(view) = self.view.borrow().clone() else { return };
        let into = self.into.get();
        let (all, mut new) = (files.len(), 0);
        let toast = adw::Toast::builder().timeout(0).build();
        for (i, file) in files.into_iter().enumerate() {
            toast.set_title(&tr("{} von {} hineingelegt", "{} of {} added").replacen("{}", &i.to_string(), 1).replacen("{}", &all.to_string(), 1));
            if i == 0 {
                self.toasts.add_toast(toast.clone());
            }
            let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
            match self.core.add(view.id, into, file).await {
                Ok(true) => new += 1,
                Ok(false) => {}
                Err(why) => self.toasts.add_toast(adw::Toast::new(&format!("{name}: {why}"))),
            }
            self.refresh().await;
        }
        toast.dismiss();
        if new < all {
            self.toasts.add_toast(adw::Toast::new(&if new == 1 { tr("1 neues Bild", "1 new picture") } else { tr("{} neue Bilder", "{} new pictures").replace("{}", &new.to_string()) }));
        }
    }
}

fn menu() -> gio::Menu {
    let menu = gio::Menu::new();
    menu.append(Some(&tr("Papierkorb", "Bin")), Some("win.bin"));
    menu.append(Some(&tr("Beim An_melden starten", "Start at _Login")), Some("win.at-login"));
    menu.append(Some(&tr("_Tastenkürzel", "_Keyboard Shortcuts")), Some("win.shortcuts"));
    menu.append(Some(&tr("_Info zu Leporello", "_About Leporello")), Some("app.about"));
    menu.append(Some(&tr("_Beenden", "_Quit")), Some("app.quit"));
    menu
}

pub fn open(app: &adw::Application) {
    let window = adw::ApplicationWindow::builder().application(app).title("Leporello").default_width(1000).default_height(720).width_request(360).height_request(294).build();
    let wait = adw::ToolbarView::builder().content(&adw::Spinner::builder().width_request(48).height_request(48).halign(gtk::Align::Center).valign(gtk::Align::Center).build()).build();
    wait.add_top_bar(&adw::HeaderBar::builder().show_title(false).build());
    window.set_content(Some(&wait));
    if !crate::quiet::quiet() {
        window.present();
    }
    glib::spawn_future_local(async move {
        match gio::spawn_blocking(Core::open).await.unwrap_or_else(|_| Err("stopped".into())) {
            Ok((core, rings)) => fill(window, core, rings).await,
            Err(why) => wait.set_content(Some(&adw::StatusPage::builder().icon_name("dialog-error-symbolic").title(tr("Leporello startet nicht", "Leporello Cannot Start")).description(glib::markup_escape_text(&why)).build())),
        }
    });
}

async fn fill(window: adw::ApplicationWindow, core: Core, rings: async_channel::Receiver<()>) {
    let (photos, albums, people, welcome) = (gallery::Gallery::new(), gallery::Albums::new(), people::People::new(), start::Start::new());
    let stack = adw::ViewStack::builder().enable_transitions(true).build();
    stack.add_titled_with_icon(photos.widget(), Some("photos"), &tr("Fotos", "Photos"), "image-x-generic-symbolic");
    stack.add_titled_with_icon(albums.widget(), Some("albums"), &tr("Alben", "Albums"), "folder-symbolic");
    stack.add_titled_with_icon(people.widget(), Some("people"), &tr("Familie", "Family"), "system-users-symbolic");

    let found = gtk::SearchEntry::builder().placeholder_text(tr("Album, Monat oder Person", "Album, month or person")).hexpand(true).build();
    let search = gtk::SearchBar::builder().child(&adw::Clamp::builder().maximum_size(400).child(&found).build()).key_capture_widget(&window).build();
    search.connect_entry(&found);

    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&adw::ViewSwitcher::builder().stack(&stack).policy(adw::ViewSwitcherPolicy::Wide).build()));
    let more = gio::Menu::new();
    more.append(Some(&tr("_Neues Album …", "_New Album…")), Some("win.album"));
    let add = adw::SplitButton::builder().icon_name("list-add-symbolic").tooltip_text(tr("Bilder hineinlegen", "Add Pictures")).dropdown_tooltip(tr("Mehr", "More")).menu_model(&more).action_name("win.add").build();
    header.pack_start(&add);
    header.pack_end(&gtk::MenuButton::builder().icon_name("open-menu-symbolic").tooltip_text(tr("Hauptmenü", "Main Menu")).menu_model(&menu()).primary(true).build());
    let look = gtk::ToggleButton::builder().icon_name("system-search-symbolic").tooltip_text(tr("Suchen", "Search")).build();
    look.bind_property("active", &search, "search-mode-enabled").bidirectional().sync_create().build();
    header.pack_end(&look);
    // Only beside the pictures is there something to choose.
    header.pack_end(&photos.choose);
    let only = photos.choose.clone();
    stack.connect_visible_child_name_notify(move |s| {
        let here = s.visible_child_name().is_some_and(|n| n == "photos");
        only.set_visible(here);
        if !here {
            only.set_active(false);
        }
    });
    let others = gtk::MenuButton::builder().tooltip_text(tr("Familien", "Families")).always_show_arrow(true).visible(false).valign(gtk::Align::Center).build();
    others.add_css_class("family");
    // A long name gives way on a narrow window.
    let family = gtk::Label::builder().ellipsize(gtk::pango::EllipsizeMode::End).max_width_chars(24).build();
    others.set_child(Some(&family));
    header.pack_start(&others);
    let switcher = adw::ViewSwitcherBar::builder().stack(&stack).build();
    let main = adw::ToolbarView::builder().content(&stack).build();
    main.add_top_bar(&header);
    main.add_top_bar(&search);
    let ending = adw::Banner::new("");
    main.add_top_bar(&ending);
    let metered = adw::Banner::builder().title(tr("Begrenztes Datenvolumen: Originale warten auf ein anderes Netz", "Limited data: originals wait for another network")).button_label(tr("Trotzdem laden", "Load Anyway")).build();
    main.add_top_bar(&metered);
    let newer = adw::Banner::new("");
    main.add_top_bar(&newer);
    main.add_bottom_bar(&switcher);
    let pages = adw::NavigationView::new();
    pages.add(&adw::NavigationPage::builder().child(&main).title("Leporello").tag("main").build());

    let faces = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).build();
    faces.add_named(welcome.widget(), Some("start"));
    faces.add_named(&pages, Some("family"));
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&faces));

    // On a narrow window the switcher moves down, as GNOME wants it.
    let narrow = adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 550sp").expect("valid"));
    narrow.add_setter(&switcher, "reveal", Some(&true.to_value()));
    let nothing = gtk::Box::default();
    narrow.add_setter(&header, "title-widget", Some(&nothing.to_value()));
    window.add_breakpoint(narrow.clone());

    let shown = Rc::new(Shown { core, window: window.clone(), toasts: toasts.clone(), pages, view: RefCell::default(), faces, welcome, photos, stack, others, family, narrow, main, ending, found, albums, people, asks: RefCell::default(), told: RefCell::default(), into: Cell::default(), open: RefCell::default() });
    shown.welcome.connect(&shown);
    shown.people.connect(&shown);

    let choose = gio::ActionEntry::builder("add").activate(glib::clone!(#[strong] shown, move |_: &adw::ApplicationWindow, _, _| {
        glib::spawn_future_local(glib::clone!(#[strong] shown, async move {
            let filter = gtk::FileFilter::new();
            filter.add_mime_type("image/*");
            filter.add_mime_type("video/*");
            let dialog = gtk::FileDialog::builder().title(tr("Bilder hineinlegen", "Add Pictures")).default_filter(&filter).build();
            let Ok(files) = dialog.open_multiple_future(Some(&shown.window)).await else { return };
            shown.add(files.iter::<gio::File>().flatten().filter_map(|f| f.path()).collect()).await;
        }));
    })).build();
    let bin = gio::ActionEntry::builder("bin").activate(glib::clone!(#[strong] shown, move |_: &adw::ApplicationWindow, _, _| gallery::bin(&shown))).build();
    let keys = gio::ActionEntry::builder("shortcuts").activate(|window: &adw::ApplicationWindow, _, _| shortcuts().present(Some(window))).build();
    let album = gio::ActionEntry::builder("album").activate(glib::clone!(#[strong] shown, move |_: &adw::ApplicationWindow, _, _| gallery::new_album(&shown, |_| {}))).build();
    let family = gio::ActionEntry::builder("family").parameter_type(Some(glib::VariantTy::INT64)).state(0i64.to_variant()).activate(glib::clone!(#[strong] shown, move |_: &adw::ApplicationWindow, _, id| {
        if let Some(id) = id.and_then(|i| i.get()) {
            shown.switch(id);
        }
    })).build();
    let withdraw = gio::ActionEntry::builder("withdraw").parameter_type(Some(glib::VariantTy::INT64)).activate(glib::clone!(#[strong] shown, move |_: &adw::ApplicationWindow, _, id| {
        if let Some(id) = id.and_then(|i| i.get()) {
            shown.withdraw(id);
        }
    })).build();
    let back = gio::ActionEntry::builder("return").parameter_type(Some(glib::VariantTy::INT64)).activate(glib::clone!(#[strong] shown, move |_: &adw::ApplicationWindow, _, id| {
        if let Some(id) = id.and_then(|i| i.get()) {
            shown.back(id);
        }
    })).build();
    let searching = gio::ActionEntry::builder("search").activate(glib::clone!(#[weak] search, move |_: &adw::ApplicationWindow, _, _| search.set_search_mode(!search.is_search_mode()))).build();
    window.add_action_entries([choose, bin, keys, album, family, withdraw, back, searching]);
    // Whatever page is open: the results are among the photos.
    search.connect_search_mode_enabled_notify(glib::clone!(#[strong] shown, move |s| {
        if s.is_search_mode() {
            shown.pages.pop_to_tag("main");
            shown.stack.set_visible_child_name("photos");
        }
    }));
    shown.found.connect_search_changed(glib::clone!(#[strong] shown, move |entry| {
        shown.photos.query.replace(entry.text().into());
        if let Some(view) = shown.view.borrow().clone() {
            shown.photos.show(&shown, &view, None);
        }
    }));
    // Closed is not gone: the family still gets its pictures. «Beenden» ends it.
    window.connect_close_request(glib::clone!(#[strong] shown, move |window| {
        if !shown.view.borrow().as_ref().is_some_and(|v| matches!(v.place, Where::Inside)) {
            return glib::Propagation::Proceed;
        }
        window.set_visible(false);
        glib::Propagation::Stop
    }));

    let drop = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
    drop.connect_drop(glib::clone!(#[strong] shown, move |_, files, _, _| {
        let Ok(files) = files.get::<gdk::FileList>() else { return false };
        if !shown.view.borrow().as_ref().is_some_and(|v| matches!(v.place, Where::Inside)) {
            return false;
        }
        let files = files.files().iter().filter_map(|f| f.path()).collect();
        glib::spawn_future_local(glib::clone!(#[strong] shown, async move { shown.add(files).await }));
        true
    }));
    window.add_controller(drop);

    // Whoever looks at it counts as being there. In the background it asks less often.
    let active = glib::clone!(#[strong] shown, move |window: &adw::ApplicationWindow| {
        let here = window.is_active();
        shown.core.album.pace(if here { 1_000 } else { 5_000 });
        if here {
            glib::spawn_future_local(glib::clone!(#[strong] shown, async move { let _ = shown.core.run(|a| a.opened()).await; }));
        }
    });
    active(&window);
    window.connect_is_active_notify(active);

    // On a hotspot or the like, only small things travel: texts, comments and previews.
    let anyway = Rc::new(Cell::new(false));
    let spare = glib::clone!(#[strong] shown, #[strong] metered, #[strong] anyway, move |net: &gio::NetworkMonitor| {
        let hold = net.is_network_metered() && !anyway.get();
        metered.set_revealed(hold);
        glib::spawn_future_local(glib::clone!(#[strong] shown, async move { shown.tell(shown.core.run(move |a| a.hold(hold)).await); }));
    });
    let net = gio::NetworkMonitor::default();
    spare(&net);
    metered.connect_button_clicked(glib::clone!(#[strong] spare, #[strong] anyway, #[strong] net, move |_| {
        anyway.set(true);
        spare(&net);
    }));
    net.connect_network_metered_notify(move |net| {
        anyway.set(false);
        spare(net);
    });

    glib::spawn_future_local(glib::clone!(#[weak] toasts, async move {
        if let Err(why) = crate::update::watch(newer, move |what| toasts.add_toast(adw::Toast::new(what))).await {
            glib::g_warning!("leporello", "updates: {why}");
        }
    }));

    shown.refresh().await;
    window.set_content(Some(&toasts));
    let inside = |shown: &Shown| shown.view.borrow().as_ref().is_some_and(|v| matches!(v.place, Where::Inside));
    if !inside(&shown) && !window.is_visible() {
        // Nothing to receive, and nobody is looking.
        return window.destroy();
    }
    let at_login = crate::quiet::action();
    window.add_action(&at_login);
    let mut asked = false;
    loop {
        if !asked && inside(&shown) {
            asked = true;
            if crate::quiet::first(&at_login).await {
                shown.toasts.add_toast(adw::Toast::new(&tr("Leporello empfängt ab jetzt auch nach dem Anmelden Bilder", "From now on, Leporello also receives pictures after you log in")));
            }
        }
        if rings.recv().await.is_err() {
            break;
        }
        shown.refresh().await;
        // Many changes at once need not be drawn one by one.
        glib::timeout_future(std::time::Duration::from_millis(300)).await;
    }
}

fn shortcuts() -> adw::ShortcutsDialog {
    let dialog = adw::ShortcutsDialog::new();
    let section = adw::ShortcutsSection::new(None);
    for (title, keys) in [
        (tr("Bilder hineinlegen", "Add Pictures"), "<Control>o"),
        (tr("Neues Album", "New Album"), "<Control>n"),
        (tr("Suchen", "Search"), "<Control>f"),
        (tr("Nächstes Bild", "Next Picture"), "Right"),
        (tr("Voriges Bild", "Previous Picture"), "Left"),
        (tr("Vollbild", "Fullscreen"), "F11"),
        (tr("Für alle löschen", "Delete for Everybody"), "Delete"),
        (tr("Tastenkürzel", "Keyboard Shortcuts"), "<Control>question"),
        (tr("Beenden", "Quit"), "<Control>q"),
    ] {
        section.add(adw::ShortcutsItem::new(&title, keys));
    }
    dialog.add(section);
    dialog
}
