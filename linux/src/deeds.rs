//! What one can do with pictures and albums besides looking at them.

use crate::gallery::{day, file_name};
use crate::people::sure;
use crate::tr;
use crate::window::Shown;
use adw::prelude::*;
use family_album_node::{AlbumView, PictureView, View, Whereabouts};
use gtk::{gio, glib};
use std::rc::Rc;

/// A menu entry that asks something first ends like this.
const ASKS: (&str, &str) = (" …", "…");

pub fn asks(text: String) -> String {
    text + &tr(ASKS.0, ASKS.1)
}

fn many(one: fn() -> String, more: fn() -> String, count: usize) -> String {
    if count == 1 { one() } else { more() }.replace("{}", &count.to_string())
}

/// For everybody, after a question. True if they are gone.
pub async fn delete(shown: &Rc<Shown>, pictures: &[PictureView]) -> bool {
    let title = many(|| tr("{} Bild für alle löschen?", "Delete {} Picture for Everyone?"), || tr("{} Bilder für alle löschen?", "Delete {} Pictures for Everyone?"), pictures.len());
    let why = format!(
        "{}\n{}: {}", tr("Sie verschwinden bei allen in der Familie.", "They disappear for everyone in the family."), tr("Papierkorb", "Bin"),
        tr("Endgültig weg in {} Tagen", "Gone for good in {} days").replace("{}", "30"),
    );
    if !sure(shown, &title, &why, &tr("Für alle löschen", "Delete for Everybody")).await {
        return false;
    }
    let ids: Vec<i64> = pictures.iter().map(|p| p.id).collect();
    let done = shown.tell(shown.core.run(move |a| ids.into_iter().try_for_each(|p| a.delete(p))).await).is_some();
    shown.refresh().await;
    done
}

/// Originals into a folder, each under the time it was taken.
pub async fn export(shown: &Rc<Shown>, pictures: Vec<PictureView>) {
    let Ok(folder) = gtk::FileDialog::builder().title(tr("Exportieren", "Export")).build().select_folder_future(Some(&shown.window)).await else { return };
    let (all, mut done) = (pictures.len(), 0);
    let count = |done: usize| tr("{0} von {1} Bildern", "{0} of {1} pictures").replace("{0}", &done.to_string()).replace("{1}", &all.to_string());
    let toast = adw::Toast::builder().title(count(0)).timeout(0).build();
    shown.toasts.add_toast(toast.clone());
    for picture in &pictures {
        // What has not arrived yet does not hold up the others.
        if shown.core.arrived(picture.id).await {
            let (name, end) = file_name(picture);
            let mut file = folder.child(format!("{name}.{end}"));
            let mut n = 2;
            while file.query_exists(gio::Cancellable::NONE) {
                file = folder.child(format!("{name} ({n}).{end}"));
                n += 1;
            }
            if shown.tell(shown.core.save(picture, &file).await).is_none() {
                break;
            }
            done += 1;
        }
        toast.set_title(&count(done));
    }
    toast.dismiss();
    shown.toasts.add_toast(adw::Toast::new(&if done == all { tr("Exportiert", "Exported") } else { count(done) }));
}

/// One click decides. Calls `then` once they are in the other album.
pub fn move_to(shown: &Rc<Shown>, pictures: Vec<i64>, from: Option<i64>, then: impl Fn() + 'static) {
    let Some(view) = shown.view.borrow().clone() else { return };
    let title = many(|| tr("{} Bild verschieben", "Move {} Picture"), || tr("{} Bilder verschieben", "Move {} Pictures"), pictures.len());
    let (page, group) = (adw::PreferencesPage::new(), adw::PreferencesGroup::new());
    page.add(&group);
    let bars = adw::ToolbarView::builder().content(&page).build();
    bars.add_top_bar(&adw::HeaderBar::new());
    let dialog = adw::Dialog::builder().title(title).content_width(420).content_height(480).child(&bars).build();
    let go = Rc::new(glib::clone!(#[strong] shown, #[weak] dialog, move |album: Option<i64>| {
        dialog.close();
        let pictures = pictures.clone();
        let then = &then;
        then();
        glib::spawn_future_local(glib::clone!(#[strong] shown, async move {
            shown.tell(shown.core.run(move |a| pictures.into_iter().try_for_each(|p| a.move_to(p, album))).await);
            shown.refresh().await;
        }));
    }));
    let new = adw::ButtonRow::builder().title(tr("Neues Album", "New Album")).start_icon_name("list-add-symbolic").build();
    new.connect_activated(glib::clone!(#[strong] shown, #[strong] go, move |_| crate::gallery::new_album(&shown, glib::clone!(#[strong] go, move |album| go(Some(album))))));
    group.add(&new);
    let row = |title: &str, icon: &str| {
        let row = adw::ActionRow::builder().title(glib::markup_escape_text(title)).activatable(true).build();
        row.add_prefix(&gtk::Image::from_icon_name(icon));
        row
    };
    for album in view.albums.iter().filter(|a| a.year.is_none() && a.deleted.is_none() && matches!(a.place, Whereabouts::Here) && Some(a.id) != from) {
        let (row, id) = (row(&album.title, "folder-symbolic"), album.id);
        row.connect_activated(glib::clone!(#[strong] go, move |_| go(Some(id))));
        group.add(&row);
    }
    if from.is_some() {
        let row = row(&tr("Nur Zeitleiste", "Only Timeline"), "image-x-generic-symbolic");
        row.set_subtitle(&tr("In keinem Album", "Not in Any Album"));
        row.connect_activated(move |_| go(None));
        group.add(&row);
    }
    dialog.present(Some(&shown.window));
}

/// The album of a picture, unless it only belongs to its year.
pub fn album_of(view: &View, picture: i64) -> Option<&AlbumView> {
    let id = view.blocks.iter().find(|b| b.pictures.iter().any(|p| p.id == picture))?.album?;
    view.albums.iter().find(|a| a.id == id && a.year.is_none())
}

/// What is known about a picture, and who has it already.
pub fn info(shown: &Rc<Shown>, picture: &PictureView) {
    let Some(view) = shown.view.borrow().clone() else { return };
    let page = adw::PreferencesPage::new();
    let facts = adw::PreferencesGroup::new();
    let time = glib::DateTime::from_unix_utc(picture.taken).and_then(|t| t.format("%H:%M")).unwrap_or_default();
    for (title, value) in [
        (tr("Aufgenommen", "Taken"), format!("{}, {time}", day(picture.taken))),
        (tr("Hinzugefügt von", "Added By"), picture.by.clone()),
        (tr("Album", "Album"), album_of(&view, picture.id).map_or_else(|| tr("Keines", "None"), |a| a.title.clone())),
        (tr("Grösse", "Size"), format!("{} · {} × {}", glib::format_size(picture.bytes), picture.width, picture.height)),
    ] {
        let row = adw::ActionRow::builder().title(title).subtitle(glib::markup_escape_text(&value)).subtitle_selectable(true).build();
        row.add_css_class("property");
        facts.add(&row);
    }
    page.add(&facts);
    let others: Vec<(i64, String)> = view.people.iter().filter(|p| p.id != view.me).map(|p| (p.id, p.name.clone())).collect();
    let alone = others.is_empty();
    if !alone {
        let group = adw::PreferencesGroup::new();
        let rows: Vec<_> = others.into_iter().map(|(id, name)| {
            let row = adw::ActionRow::builder().title(glib::markup_escape_text(&name)).build();
            let face = adw::Avatar::builder().size(32).text(&name).show_initials(true).build();
            face.set_custom_image(shown.core.face(id).as_ref());
            row.add_prefix(&face);
            let there = gtk::Image::from_icon_name("object-select-symbolic");
            there.set_visible(false);
            row.add_suffix(&there);
            group.add(&row);
            (id, row, there)
        }).collect();
        page.add(&group);
        let (core, id) = (shown.core.clone(), picture.id);
        let group = group.downgrade();
        glib::spawn_future_local(async move {
            // Goes on counting while somebody looks.
            while let Ok(has) = core.run(move |a| Ok(a.who_has(id))).await {
                let Some(group) = group.upgrade() else { return };
                let there = rows.iter().filter(|(id, ..)| has.contains(id)).count();
                group.set_title(&tr("Bei {0} von {1} angekommen", "Arrived with {0} of {1}").replace("{0}", &there.to_string()).replace("{1}", &rows.len().to_string()));
                for (id, row, mark) in &rows {
                    let there = has.contains(id);
                    mark.set_visible(there);
                    row.set_subtitle(&if there { tr("Hat es", "Has It") } else { tr("Unterwegs", "On Its Way") });
                }
                drop(group);
                glib::timeout_future_seconds(2).await;
            }
        });
    }
    let bars = adw::ToolbarView::builder().content(&page).build();
    bars.add_top_bar(&adw::HeaderBar::new());
    adw::Dialog::builder().title(tr("Info", "Info")).content_width(420).content_height(if alone { 330 } else { 520 }).child(&bars).build().present(Some(&shown.window));
}

/// What can be done with the album that is open. `page` carries its name.
pub fn album_menu(shown: &Rc<Shown>, album: i64, page: &adw::NavigationPage) -> Option<gtk::MenuButton> {
    let view = shown.view.borrow().clone()?;
    let open = view.albums.iter().find(|a| a.id == album)?;
    let (real, may_delete) = (open.year.is_none(), open.may_delete);
    let (menu, actions) = (gio::Menu::new(), gio::SimpleActionGroup::new());
    let add = |label: String, key: &str, act: fn(Rc<Shown>, i64, adw::NavigationPage)| {
        menu.append(Some(&label), Some(&format!("album.{key}")));
        let action = gio::SimpleAction::new(key, None);
        action.connect_activate(glib::clone!(#[weak] shown, #[weak] page, move |_, _| act(shown, album, page)));
        actions.add_action(&action);
    };
    add(asks(tr("Exportieren", "Export")), "export", |shown, album, _| {
        glib::spawn_future_local(async move {
            let Some(view) = shown.view.borrow().clone() else { return };
            export(&shown, crate::gallery::pictures(&view, Some(album))).await;
        });
    });
    // The pictures of a year are no album that somebody made.
    if real {
        add(asks(tr("Umbenennen", "Rename")), "rename", rename_album);
        add(asks(tr("Von diesem Gerät nehmen", "Take Off This Device")), "drop", |shown, album, page| {
            glib::spawn_future_local(async move {
                let Some(view) = shown.view.borrow().clone() else { return };
                let size = glib::format_size(crate::gallery::pictures(&view, Some(album)).iter().map(|p| p.bytes).sum());
                let why = tr("{0} werden frei. Die Familie behält «{1}», und du kannst es wieder laden.", "This frees {0}. The family keeps “{1}”, and you can get it back.").replace("{0}", &size).replace("{1}", &page.title());
                if sure(&shown, &tr("Von diesem Gerät nehmen", "Take Off This Device"), &why, &tr("Von diesem Gerät nehmen", "Take Off This Device")).await
                    && shown.tell(shown.core.run(move |a| a.drop_album(album)).await).is_some() {
                    shown.pages.pop_to_tag("main");
                }
                shown.refresh().await;
            });
        });
    }
    if may_delete {
        add(asks(tr("Für alle löschen", "Delete for Everybody")), "delete", |shown, album, page| {
            glib::spawn_future_local(async move {
                let own = shown.view.borrow().as_ref().and_then(|v| v.albums.iter().find(|a| a.id == album).map(|a| a.own)).unwrap_or(0);
                let title = tr("«{}» für alle löschen?", "Delete “{}” for Everybody?").replace("{}", &page.title());
                let dialog = adw::AlertDialog::new(Some(&title), Some(&tr("Die Bilder der anderen bleiben in der Zeitleiste.", "Pictures from others stay in the timeline.")));
                dialog.add_responses(&[("no", &tr("Abbrechen", "Cancel")), ("album", &tr("Nur das Album", "Only the Album"))]);
                dialog.set_response_appearance("album", adw::ResponseAppearance::Destructive);
                if own > 0 {
                    dialog.add_response("own", &tr("Album und meine Bilder", "Album and My Pictures"));
                    dialog.set_response_appearance("own", adw::ResponseAppearance::Destructive);
                }
                let choice = dialog.choose_future(Some(&shown.window)).await;
                if choice != "no" && choice != "close" && shown.tell(shown.core.run(move |a| a.delete_album(album, choice == "own")).await).is_some() {
                    shown.pages.pop_to_tag("main");
                }
                shown.refresh().await;
            });
        });
    }
    let button = gtk::MenuButton::builder().icon_name("view-more-symbolic").tooltip_text(tr("Mehr", "More")).menu_model(&menu).build();
    button.insert_action_group("album", Some(&actions));
    Some(button)
}

fn rename_album(shown: Rc<Shown>, album: i64, page: adw::NavigationPage) {
    let (dialog, group, done) = crate::start::form(&tr("Umbenennen", "Rename"), &tr("Fertig", "Done"));
    let before = page.title().to_string();
    let name = adw::EntryRow::builder().title(tr("Name des Albums", "Name of the Album")).text(&before).activates_default(true).build();
    group.add(&name);
    dialog.set_focus(Some(&name));
    name.connect_changed(glib::clone!(#[weak] done, move |n| done.set_sensitive(!n.text().trim().is_empty() && n.text().trim() != before)));
    done.connect_clicked(glib::clone!(#[strong] shown, #[weak] dialog, move |_| {
        let title = name.text().trim().to_string();
        dialog.close();
        glib::spawn_future_local(glib::clone!(#[strong] shown, #[strong] page, async move {
            let new = title.clone();
            if shown.tell(shown.core.run(move |a| a.rename_album(album, new)).await).is_some() {
                page.set_title(&title);
            }
            shown.refresh().await;
        }));
    }));
    dialog.present(Some(&shown.window));
}

/// Brings an album back that was taken off this device.
pub async fn fetch(shown: Rc<Shown>, album: i64, title: String, bytes: u64) {
    let dialog = adw::AlertDialog::new(Some(&tr("«{}» wieder laden?", "Get “{}” Back?").replace("{}", &title)), Some(&format!("{}: {}", tr("Grösse", "Size"), glib::format_size(bytes))));
    dialog.add_responses(&[("no", &tr("Abbrechen", "Cancel")), ("yes", &tr("Laden", "Get It"))]);
    dialog.set_response_appearance("yes", adw::ResponseAppearance::Suggested);
    if dialog.choose_future(Some(&shown.window)).await == "yes" {
        shown.tell(shown.core.run(move |a| a.fetch_album(album)).await);
        shown.refresh().await;
    }
}
