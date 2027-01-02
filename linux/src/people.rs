//! Who is in the family, and who comes in.

use crate::tr;
use crate::window::Shown;
use adw::prelude::*;
use family_album_node::{Album, AskingView, Failure, PersonView, RoleView, View, Where};
use gtk::{gio, glib};
use std::cell::RefCell;
use std::rc::Rc;

pub struct People {
    page: adw::PreferencesPage,
    groups: RefCell<Vec<adw::PreferencesGroup>>,
    invite: adw::ButtonRow,
    found: adw::ButtonRow,
    join: adw::ButtonRow,
    rename: adw::ButtonRow,
    leave: adw::ButtonRow,
    dissolve: adw::ButtonRow,
    /// What is shown now; drawn anew only if it changes, so that nobody loses their place.
    now: RefCell<String>,
}

impl People {
    pub fn new() -> Self {
        let row = |title: String, icon: &str| adw::ButtonRow::builder().title(title).start_icon_name(icon).build();
        let (leave, dissolve) = (adw::ButtonRow::new(), adw::ButtonRow::builder().title(tr("Für alle löschen", "Delete for Everybody")).build());
        dissolve.add_css_class("destructive-action");
        let page = adw::PreferencesPage::new();
        Self { page, groups: RefCell::default(), invite: row(tr("Einladen", "Invite"), "contact-new-symbolic"), found: row(tr("Gründen", "Start"), "list-add-symbolic"), join: row(tr("Beitreten", "Join"), "system-users-symbolic"), rename: row(tr("Familie umbenennen", "Rename Family"), "document-edit-symbolic"), leave, dissolve, now: RefCell::default() }
    }

    pub fn widget(&self) -> &adw::PreferencesPage {
        &self.page
    }

    pub fn connect(&self, shown: &Rc<Shown>) {
        self.invite.connect_activated(glib::clone!(#[strong] shown, move |_| {
            glib::spawn_future_local(glib::clone!(#[strong] shown, async move {
                if let Some(code) = shown.tell(shown.core.run(|a| a.invite(false)).await) {
                    invitation(&shown, code);
                }
            }));
        }));
        self.found.connect_activated(glib::clone!(#[strong] shown, move |_| crate::start::found(&shown)));
        self.join.connect_activated(glib::clone!(#[strong] shown, move |_| crate::start::join(&shown)));
        self.rename.connect_activated(glib::clone!(#[strong] shown, move |_| rename(&shown)));
        self.leave.connect_activated(glib::clone!(#[strong] shown, move |_| { glib::spawn_future_local(leave(shown.clone())); }));
        self.dissolve.connect_activated(glib::clone!(#[strong] shown, move |_| { glib::spawn_future_local(dissolve(shown.clone())); }));
    }

    pub fn show(&self, shown: &Rc<Shown>, view: &View) {
        let people = view.people.iter().map(|p| format!("{}{}{}{}{}{}{:?}", p.id, p.name, p.missing, p.online, p.busy, matches!(p.role, RoleView::Admin) as u8 + 2 * matches!(p.role, RoleView::Head) as u8, p.face));
        let now = people.chain(view.asking.iter().map(|a| format!("?{}", a.id))).chain([view.family.clone(), view.id.to_string(), matches!(view.place, Where::Inside).to_string()]).collect::<Vec<_>>().join("\n");
        if self.now.replace(now.clone()) == now {
            return;
        }
        for group in self.groups.take() {
            for row in [&self.invite, &self.found, &self.join, &self.rename, &self.leave, &self.dissolve] {
                if row.is_ancestor(&group) {
                    group.remove(row);
                }
            }
            self.page.remove(&group);
        }
        let mut groups = vec![];
        if !view.asking.is_empty() {
            let group = adw::PreferencesGroup::builder().title(tr("Wollen dazu", "Want to Join")).build();
            for asking in &view.asking {
                let about = if asking.own { tr("Dein neues Gerät?", "Your new device?") } else { tr("Eingeladen von {}", "Invited by {}").replace("{}", &asking.invited_by) };
                let row = adw::ActionRow::builder().title(glib::markup_escape_text(&asking.name)).subtitle(glib::markup_escape_text(&about)).activatable(true).build();
                if asking.own { row.add_prefix(&gtk::Image::from_icon_name("phone-symbolic")) } else { row.add_prefix(&adw::Avatar::new(40, Some(&asking.name), true)) }
                row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
                let (asking, family) = (AskingView { id: asking.id, name: asking.name.clone(), invited_by: asking.invited_by.clone(), own: asking.own }, view.family.clone());
                row.connect_activated(glib::clone!(#[weak] shown, move |_| let_in(&shown, &asking, &family)));
                group.add(&row);
            }
            groups.push(group);
        }
        let group = adw::PreferencesGroup::builder().title(glib::markup_escape_text(&view.family)).build();
        for person in &view.people {
            let me = person.id == view.me;
            let role = match person.role {
                RoleView::Head => Some(tr("Haupt-Admin", "Head Admin")),
                RoleView::Admin => Some("Admin".into()),
                RoleView::Member => None,
            };
            let state = match person.missing {
                _ if person.busy => tr("Bilder unterwegs", "Exchanging pictures"),
                0 => tr("Alles da", "Has everything"),
                1 => tr("1 Bild fehlt noch", "1 picture to go"),
                n => tr("{} Bilder fehlen noch", "{} pictures to go").replace("{}", &n.to_string()),
            };
            let name = if me { format!("{} ({})", person.name, tr("du", "you")) } else { person.name.clone() };
            let about: Vec<String> = role.into_iter().chain([state]).collect();
            let row = adw::ActionRow::builder().title(glib::markup_escape_text(&name)).subtitle(about.join(" · ")).build();
            let avatar = adw::Avatar::new(40, Some(&person.name), true);
            avatar.set_custom_image(person.face.and_then(|_| shown.core.face(person.id)).as_ref());
            row.add_prefix(&avatar);
            if me && matches!(view.place, Where::Inside) {
                row.set_activatable(true);
                row.connect_activated(glib::clone!(#[weak] shown, move |_| myself(&shown)));
                row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
            }
            if person.online {
                let dot = gtk::Label::new(Some(&tr("Online", "Online")));
                dot.add_css_class("success");
                dot.add_css_class("caption");
                row.add_suffix(&dot);
            }
            if let Some(button) = manage(shown, view, person) {
                row.add_suffix(&button);
            }
            group.add(&row);
        }
        groups.push(group);
        if let Where::Inside = view.place {
            let group = adw::PreferencesGroup::new();
            group.add(&self.invite);
            if view.people.iter().any(|p| p.id == view.me && !matches!(p.role, RoleView::Member)) {
                group.add(&self.rename);
            }
            groups.push(group);
        }
        let further = adw::PreferencesGroup::builder().title(tr("Weitere Familie oder Gruppe", "Further Family or Group")).description(tr("Mit eigenen Leuten und eigenen Alben", "With its own people and albums")).build();
        further.add(&self.found);
        further.add(&self.join);
        groups.push(further);
        let last = adw::PreferencesGroup::new();
        let (inside, alone) = (matches!(view.place, Where::Inside), view.people.len() < 2 && view.devices.len() < 2);
        self.leave.set_title(&if !inside { tr("«{}» von diesem Gerät löschen", "Delete “{}” from This Device") } else if alone { tr("«{}» löschen", "Delete “{}”") } else { tr("«{}» verlassen", "Leave “{}”") }.replace("{}", &view.family));
        if inside && !alone { self.leave.remove_css_class("destructive-action") } else { self.leave.add_css_class("destructive-action") }
        last.add(&self.leave);
        if inside && !alone && view.people.iter().any(|p| p.id == view.me && matches!(p.role, RoleView::Head)) {
            last.add(&self.dissolve);
        }
        groups.push(last);
        groups.iter().for_each(|g| self.page.add(g));
        self.groups.replace(groups);
    }
}

/// Nobody comes in without a person having looked at the name.
pub fn let_in(shown: &Rc<Shown>, asking: &AskingView, family: &str) {
    let (id, name, by) = (asking.id, &asking.name, &asking.invited_by);
    let (title, why) = if asking.own {
        (tr("«{}» hinzufügen?", "Add “{}”?").replace("{}", name), tr("Das Gerät gehört dann zu dir und sieht alles. Bestätige nur, wenn du gerade selbst ein Gerät hinzufügst.", "It will belong to you and see everything. Confirm only if you are adding a device yourself right now."))
    } else {
        (tr("{} dazulassen?", "Let {} In?").replace("{}", name), tr("Eingeladen von {1}. {0} sieht danach alle Fotos von «{2}».", "Invited by {1}. {0} will then see all photos of “{2}”.").replace("{0}", name).replace("{1}", by).replace("{2}", family))
    };
    let dialog = adw::AlertDialog::new(Some(&title), Some(&why));
    dialog.add_responses(&[("later", &tr("Später", "Later")), ("no", &tr("Ablehnen", "Decline")), ("yes", &if asking.own { tr("Hinzufügen", "Add") } else { tr("Dazulassen", "Let In") })]);
    dialog.set_response_appearance("no", adw::ResponseAppearance::Destructive);
    dialog.set_response_appearance("yes", adw::ResponseAppearance::Suggested);
    dialog.set_close_response("later");
    glib::spawn_future_local(glib::clone!(#[strong] shown, async move {
        let answer = dialog.choose_future(Some(&shown.window)).await;
        match answer.as_str() {
            "yes" => { shown.tell(shown.core.run(move |a| a.confirm(id)).await); }
            "no" => { shown.tell(shown.core.run(move |a| a.decline(id)).await); }
            _ => return,
        }
        shown.refresh().await;
    }));
}

/// Asks a question with one answer that changes something.
pub async fn sure(shown: &Rc<Shown>, title: &str, why: &str, yes: &str) -> bool {
    let dialog = adw::AlertDialog::new(Some(title), Some(why));
    dialog.add_responses(&[("no", &tr("Abbrechen", "Cancel")), ("yes", yes)]);
    dialog.set_response_appearance("yes", adw::ResponseAppearance::Destructive);
    dialog.choose_future(Some(&shown.window)).await == "yes"
}

/// Asks what leaving means for this person: they may be alone, the head, or out already.
async fn leave(shown: Rc<Shown>) {
    let Some(view) = shown.view.borrow().clone() else { return };
    let (id, name) = (view.id, view.family.as_str());
    let others: Vec<_> = view.people.iter().filter(|p| p.id != view.me).collect();
    let called = |de: &str, en: &str| tr(de, en).replace("{}", name);
    if !matches!(view.place, Where::Inside) {
        if sure(&shown, &called("«{}» von diesem Gerät löschen?", "Delete “{}” from This Device?"), &tr("Du bist nicht mehr in dieser Familie. Was hier ist, ist danach endgültig weg. Die anderen behalten alles.", "You are no longer in this family. What is here will be gone for good. The others keep everything."), &tr("Löschen", "Delete")).await {
            shown.tell(shown.core.run(move |a| a.forget(id)).await);
        }
        return shown.refresh().await;
    }
    // With further devices only this one leaves, and the person stays.
    let further = view.devices.len() > 1;
    if others.is_empty() && !further {
        if sure(&shown, &called("«{}» löschen?", "Delete “{}”?"), &tr("Du bist allein in dieser Familie. Alle Alben und Bilder darin sind danach endgültig weg.", "You are alone in this family. All albums and pictures in it will be gone for good."), &tr("Löschen", "Delete")).await {
            shown.tell(shown.core.run(move |a| a.leave(id, None)).await);
        }
        return shown.refresh().await;
    }
    let mut why = tr("Die Familie verschwindet hier sofort. Deine Bilder bleiben bei den anderen.", "The family disappears from here at once. Your pictures stay with the others.");
    match view.families.iter().find(|f| f.id == id).map_or(0, |f| f.only_here) {
        0 => {}
        1 => why += &tr(" 1 Bild ist erst auf diesem Gerät. Es geht im Hintergrund noch zu den anderen.", " 1 picture is only on this device so far. It still goes to the others in the background."),
        n => why += &tr(" {} Bilder sind erst auf diesem Gerät. Sie gehen im Hintergrund noch zu den anderen.", " {} pictures are only on this device so far. They still go to the others in the background.").replace("{}", &n.to_string()),
    }
    let dialog = adw::AlertDialog::new(Some(&called("«{}» verlassen?", "Leave “{}”?")), Some(&why));
    dialog.add_responses(&[("no", &tr("Abbrechen", "Cancel")), ("yes", &tr("Verlassen", "Leave"))]);
    dialog.set_response_appearance("yes", adw::ResponseAppearance::Destructive);
    // The family must not be left without a head.
    let heirs = (!further && view.people.iter().any(|p| p.id == view.me && matches!(p.role, RoleView::Head))).then(|| {
        let mut heirs = others.clone();
        heirs.sort_by_key(|p| !matches!(p.role, RoleView::Admin));
        let names = gtk::StringList::new(&heirs.iter().map(|p| p.name.as_str()).collect::<Vec<_>>());
        let row = adw::ComboRow::builder().title(tr("Neuer Haupt-Admin", "New Head Admin")).model(&names).build();
        let group = adw::PreferencesGroup::new();
        group.add(&row);
        dialog.set_extra_child(Some(&group));
        (row, heirs.iter().map(|p| p.id).collect::<Vec<_>>())
    });
    if dialog.choose_future(Some(&shown.window)).await == "yes" {
        let heir = heirs.and_then(|(row, ids)| ids.get(row.selected() as usize).copied());
        shown.tell(shown.core.run(move |a| a.leave(id, heir)).await);
    }
    shown.refresh().await;
}

async fn dissolve(shown: Rc<Shown>) {
    let Some(view) = shown.view.borrow().clone() else { return };
    let (id, title) = (view.id, tr("«{}» für alle löschen?", "Delete “{}” for Everybody?").replace("{}", &view.family));
    let why = tr("Die Familie verschwindet hier sofort. Auf den Geräten der anderen werden alle Alben und Bilder in 30 Tagen gelöscht. So lange kannst du es zurücknehmen.", "The family disappears from here at once. On the devices of the others, all albums and pictures are deleted in 30 days. You can take it back until then.");
    if sure(&shown, &title, &why, &tr("Für alle löschen", "Delete for Everybody")).await {
        shown.tell(shown.core.run(move |a| a.dissolve(id)).await);
        shown.refresh().await;
    }
}

/// How the others see this person.
fn myself(shown: &Rc<Shown>) {
    let Some(view) = shown.view.borrow().clone() else { return };
    let Some(person) = view.people.iter().find(|p| p.id == view.me) else { return };
    let name = adw::EntryRow::builder().title(tr("Dein Name", "Your Name")).text(&person.name).activates_default(true).build();
    let portrait = crate::start::Portrait::new(shown, &name, person.face.and_then(|_| shown.core.face(person.id)));
    let (dialog, group, done) = crate::start::form_below(&tr("Name und Bild", "Name and Picture"), &tr("Fertig", "Done"), Some(&portrait));
    group.add(&name);
    done.set_sensitive(true);
    name.connect_changed(glib::clone!(#[weak] done, move |n| done.set_sensitive(!n.text().trim().is_empty())));
    let before = person.name.clone();
    done.connect_clicked(glib::clone!(#[strong] shown, #[weak] dialog, move |_| {
        let (name, face) = (Some(name.text().trim().to_string()).filter(|n| *n != before), portrait.chosen());
        dialog.close();
        glib::spawn_future_local(glib::clone!(#[strong] shown, async move {
            shown.tell(shown.core.run(move |a| {
                if let Some(name) = name {
                    a.rename(name)?;
                }
                face.map_or(Ok(()), |face| a.set_face(face))
            }).await);
            shown.refresh().await;
        }));
    }));
    dialog.present(Some(&shown.window));
}

fn rename(shown: &Rc<Shown>) {
    let Some(view) = shown.view.borrow().clone() else { return };
    let (dialog, group, done) = crate::start::form(&tr("Familie umbenennen", "Rename Family"), &tr("Fertig", "Done"));
    let name = adw::EntryRow::builder().title(tr("Name der Familie oder Gruppe", "Name of the Family or Group")).text(&view.family).activates_default(true).build();
    group.add(&name);
    let before = view.family.clone();
    name.connect_changed(glib::clone!(#[weak] done, move |n| done.set_sensitive(!n.text().trim().is_empty() && n.text().trim() != before)));
    done.connect_clicked(glib::clone!(#[strong] shown, #[weak] dialog, move |_| {
        let name = name.text().trim().to_string();
        dialog.close();
        glib::spawn_future_local(glib::clone!(#[strong] shown, async move {
            shown.tell(shown.core.run(move |a| a.rename_family(name)).await);
            shown.refresh().await;
        }));
    }));
    dialog.present(Some(&shown.window));
}

/// What an admin can do for or with somebody. Only what is allowed is offered.
fn manage(shown: &Rc<Shown>, view: &View, person: &PersonView) -> Option<gtk::MenuButton> {
    let mine = view.people.iter().find(|p| p.id == view.me).map(|p| p.role)?;
    if person.id == view.me || !matches!(view.place, Where::Inside) {
        return None;
    }
    let (id, name) = (person.id, person.name.clone());
    let menu = gio::Menu::new();
    let actions = gio::SimpleActionGroup::new();
    let add = |label: String, key: &str, act: Box<dyn Fn()>| {
        menu.append(Some(&label), Some(&format!("person.{key}")));
        let action = gio::SimpleAction::new(key, None);
        action.connect_activate(move |_, _| act());
        actions.add_action(&action);
    };
    let run = |shown: &Rc<Shown>, question: Option<(String, String, String)>, what: fn(&Album, i64) -> std::result::Result<(), Failure>| -> Box<dyn Fn()> {
        let shown = Rc::downgrade(shown);
        Box::new(move || {
            let (Some(shown), question) = (shown.upgrade(), question.clone()) else { return };
            glib::spawn_future_local(async move {
                if let Some((title, why, yes)) = question {
                    if !sure(&shown, &title, &why, &yes).await {
                        return;
                    }
                }
                shown.tell(shown.core.run(move |a| what(a, id)).await);
                shown.refresh().await;
            });
        })
    };
    if matches!(mine, RoleView::Head) {
        if matches!(person.role, RoleView::Admin) {
            add(tr("Nicht mehr Admin", "No Longer Admin"), "member", run(shown, None, |a, id| a.set_admin(id, false)));
            let ask = (tr("Haupt-Rolle an {} übergeben?", "Hand the Head Role to {}?").replace("{}", &name), tr("Nur {} kann sie dir zurückgeben. Du bleibst Admin.", "Only {} can give it back to you. You stay an admin.").replace("{}", &name), tr("Übergeben", "Hand Over"));
            add(tr("Haupt-Rolle übergeben …", "Hand Over Head Role…"), "head", run(shown, Some(ask), |a, id| a.hand_over(id)));
        } else {
            add(tr("Zum Admin machen", "Make Admin"), "admin", run(shown, None, |a, id| a.set_admin(id, true)));
        }
    }
    if matches!(person.role, RoleView::Member) {
        let ask = (tr("{} entfernen?", "Remove {}?").replace("{}", &name), tr("{} behält, was schon angekommen ist, bekommt aber nichts Neues mehr.", "{} keeps what has arrived already but gets nothing new.").replace("{}", &name), tr("Entfernen", "Remove"));
        add(tr("Entfernen …", "Remove…"), "remove", run(shown, Some(ask), |a, id| a.remove(id)));
    }
    if menu.n_items() == 0 {
        return None;
    }
    let button = gtk::MenuButton::builder().icon_name("view-more-symbolic").tooltip_text(tr("{} verwalten", "Manage {}").replace("{}", &name)).menu_model(&menu).valign(gtk::Align::Center).build();
    button.add_css_class("flat");
    button.insert_action_group("person", Some(&actions));
    Some(button)
}

/// The code to scan, or to hand on as text to a computer without a camera.
fn invitation(shown: &Rc<Shown>, code: String) {
    let name = shown.view.borrow().as_ref().and_then(|v| v.people.iter().find(|p| p.id == v.me).map(|p| p.name.clone())).unwrap_or_default();
    let Some(picture) = crate::code::picture(&code, &name) else { return };
    let copy = gtk::Button::builder().label(tr("Als Text kopieren", "Copy as Text")).halign(gtk::Align::Center).build();
    copy.add_css_class("pill");
    let what = gtk::Label::builder().label(tr("Mit Leporello auf dem anderen Gerät scannen. Die Einladung gilt für eine Person, und du bestätigst sie danach.", "Scan it with Leporello on the other device. The invitation is for one person, and you confirm them afterwards.")).wrap(true).justify(gtk::Justification::Center).build();
    let whole = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(18).margin_start(24).margin_end(24).margin_top(6).margin_bottom(24).build();
    whole.append(&picture);
    whole.append(&what);
    whole.append(&copy);
    let bars = adw::ToolbarView::builder().content(&whole).build();
    bars.add_top_bar(&adw::HeaderBar::new());
    let dialog = adw::Dialog::builder().title(tr("Einladung", "Invitation")).content_width(400).child(&bars).build();
    let toasts = shown.toasts.clone();
    copy.connect_clicked(glib::clone!(#[weak] dialog, move |button| {
        button.clipboard().set_text(&code);
        toasts.add_toast(adw::Toast::new(&tr("Einladung kopiert", "Invitation copied")));
        dialog.close();
    }));
    dialog.present(Some(&shown.window));
}
