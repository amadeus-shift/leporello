//! What the family says about a picture, beside it.

use crate::core::Core;
use crate::tr;
use adw::prelude::*;
use family_album_node::{CommentView, ReactionView};
use gtk::{gdk, gio, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The same as on the phone.
const EMOJIS: [&str; 6] = ["❤️", "😂", "😮", "😢", "👍", "🎉"];

/// As on the phone.
const LONGEST: i32 = 2000;

/// What the field at the bottom is for.
#[derive(Clone, Copy, PartialEq, Default)]
enum Purpose {
    #[default]
    New,
    Answer(i64),
    Edit(i64),
}

pub struct Talk {
    pub whole: adw::ToolbarView,
    pub entry: gtk::TextView,
    core: Core,
    window: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    faces: gtk::Stack,
    list: gtk::ListBox,
    feelings: gtk::Box,
    send: gtk::Button,
    about: gtk::Box,
    what: gtk::Label,
    purpose: Cell<Purpose>,
    picture: Cell<i64>,
    now: RefCell<String>,
    /// Lies over the picture. What somebody else chose flies by here.
    pub stage: gtk::Box,
    playing: Cell<bool>,
}

/// Which reactions have been played, one per line, also after a restart.
fn played() -> std::path::PathBuf {
    glib::user_data_dir().join("leporello-cheered")
}

/// What the others chose: on which comment or the picture itself, the emoji, and who. Names are all there is.
fn cheers(comments: &[CommentView], reactions: &[ReactionView], me: &str) -> Vec<(i64, String, String)> {
    let of = |on: i64, all: &[ReactionView]| -> Vec<(i64, String, String)> {
        all.iter().flat_map(|r| {
            let mut by = r.by.clone();
            if let Some(at) = by.iter().position(|n| r.mine && n == me) {
                by.remove(at);
            }
            by.into_iter().map(move |name| (on, r.emoji.clone(), name))
        }).collect()
    };
    of(0, reactions).into_iter().chain(comments.iter().flat_map(|c| of(c.id, &c.reactions))).collect()
}

fn names(reactions: &[ReactionView]) -> String {
    reactions.iter().map(|r| format!("{}{}{}", r.emoji, r.by.join(","), r.mine)).collect()
}

fn written(b: &gtk::TextBuffer) -> String {
    b.text(&b.start_iter(), &b.end_iter(), false).trim().to_string()
}

impl Talk {
    pub fn new(core: &Core, window: &adw::ApplicationWindow, toasts: &adw::ToastOverlay) -> Rc<Self> {
        let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).build();
        // Lets the colour of the sidebar through.
        list.add_css_class("navigation-sidebar");
        let faces = gtk::Stack::new();
        let empty = adw::StatusPage::builder().title(tr("Noch keine Kommentare", "No Comments Yet")).build();
        empty.add_css_class("compact");
        faces.add_named(&empty, Some("empty"));
        faces.add_named(&gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&list).build(), Some("all"));
        let feelings = gtk::Box::builder().homogeneous(true).margin_start(12).margin_end(12).margin_top(6).margin_bottom(6).build();
        // Room for a few lines from the start; it grows with the words.
        let entry = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).top_margin(10).bottom_margin(10).left_margin(12).right_margin(12).accepts_tab(false).build();
        let words = tr("Kommentar schreiben", "Write a Comment");
        entry.update_property(&[gtk::accessible::Property::Label(&words)]);
        let scroll = gtk::ScrolledWindow::builder().child(&entry).min_content_height(84).max_content_height(260).propagate_natural_height(true).hscrollbar_policy(gtk::PolicyType::Never).overflow(gtk::Overflow::Hidden).build();
        scroll.add_css_class("card");
        scroll.add_css_class("write");
        let hint = gtk::Label::builder().label(&words).margin_top(10).margin_start(12).margin_end(12).halign(gtk::Align::Start).valign(gtk::Align::Start).ellipsize(gtk::pango::EllipsizeMode::End).can_target(false).build();
        hint.add_css_class("dimmed");
        let field = gtk::Overlay::builder().child(&scroll).hexpand(true).build();
        field.add_overlay(&hint);
        let send = gtk::Button::builder().icon_name("go-up-symbolic").tooltip_text(tr("Senden", "Send")).sensitive(false).valign(gtk::Align::End).build();
        send.add_css_class("circular");
        send.add_css_class("suggested-action");
        entry.buffer().connect_changed(glib::clone!(#[weak] send, #[weak] hint, move |b| {
            send.set_sensitive(!written(b).is_empty() && b.char_count() <= LONGEST);
            hint.set_visible(b.char_count() == 0);
        }));
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        line.append(&field);
        line.append(&send);
        let what = gtk::Label::builder().xalign(0.).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).build();
        what.add_css_class("caption");
        let cancel = gtk::Button::builder().icon_name("window-close-symbolic").tooltip_text(tr("Abbrechen", "Cancel")).build();
        cancel.add_css_class("flat");
        cancel.add_css_class("circular");
        let about = gtk::Box::builder().spacing(6).visible(false).build();
        about.append(&what);
        about.append(&cancel);
        let bottom = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).margin_start(12).margin_end(12).margin_top(6).margin_bottom(12).build();
        bottom.append(&about);
        bottom.append(&line);
        let whole = adw::ToolbarView::builder().content(&faces).build();
        whole.add_top_bar(&feelings);
        whole.add_bottom_bar(&bottom);
        let talk = Rc::new(Self {
            whole, entry, core: core.clone(), window: window.clone(), toasts: toasts.clone(), faces, list, feelings, send, about, what, purpose: Cell::default(), picture: Cell::default(), now: RefCell::default(),
            stage: gtk::Box::builder().halign(gtk::Align::Center).valign(gtk::Align::Center).can_target(false).build(), playing: Cell::default(),
        });
        // Enter sends, Shift+Enter begins a new line.
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed(glib::clone!(#[weak] talk, #[upgrade_or] glib::Propagation::Proceed, move |keys, key, _, held| {
            if !matches!(key, gdk::Key::Return | gdk::Key::KP_Enter) || held.contains(gdk::ModifierType::SHIFT_MASK) {
                return glib::Propagation::Proceed;
            }
            // Enter may also finish a word of an input method, as in Japanese.
            if !keys.current_event().is_some_and(|e| talk.entry.im_context_filter_keypress(&e)) {
                talk.say();
            }
            glib::Propagation::Stop
        }));
        talk.entry.add_controller(keys);
        talk.send.connect_clicked(glib::clone!(#[weak] talk, move |_| talk.say()));
        cancel.connect_clicked(glib::clone!(#[weak] talk, move |_| {
            if matches!(talk.purpose.get(), Purpose::Edit(_)) {
                talk.entry.buffer().set_text("");
            }
            talk.write(Purpose::New, "");
        }));
        talk
    }

    fn write(&self, purpose: Purpose, what: &str) {
        self.purpose.set(purpose);
        self.what.set_label(what);
        self.about.set_visible(purpose != Purpose::New);
        if purpose != Purpose::New {
            self.entry.grab_focus();
            let text = self.entry.buffer();
            text.place_cursor(&text.end_iter());
        }
    }

    /// Looks again at what is said about a picture.
    pub async fn look(self: &Rc<Self>, picture: i64) {
        if self.picture.replace(picture) != picture && self.purpose.get() != Purpose::New {
            // An answer belongs to the picture it was begun at.
            self.entry.buffer().set_text("");
            self.write(Purpose::New, "");
        }
        let Ok((comments, reactions)) = self.core.run(move |a| Ok((a.comments(picture), a.reactions(picture)))).await else { return };
        if self.picture.get() == picture {
            self.show(picture, &comments, &reactions);
            self.cheer(picture, &comments, &reactions).await;
        }
    }

    /// Each reaction of somebody else flies by once: at once while the picture is open, otherwise the next time it is.
    async fn cheer(self: &Rc<Self>, picture: i64, comments: &[CommentView], reactions: &[ReactionView]) {
        // Most pictures have none, and then there is nothing to remember either.
        let before = std::fs::read_to_string(played()).unwrap_or_default();
        let here = format!("{picture} ");
        if self.playing.get() || reactions.is_empty() && comments.iter().all(|c| c.reactions.is_empty()) && !before.lines().any(|l| l.starts_with(&here)) {
            return;
        }
        let Ok(view) = self.core.view().await else { return };
        let me = view.people.iter().find(|p| p.id == view.me).map(|p| p.name.clone()).unwrap_or_default();
        let all: Vec<_> = cheers(comments, reactions, &me).into_iter().map(|c| (format!("{here}{} {} {}", c.0, c.1, c.2), c)).collect();
        let fresh: Vec<_> = all.iter().filter(|(line, _)| !before.lines().any(|l| l == line)).collect();
        // What was taken back may come again.
        let now: String = before.lines().filter(|l| !l.starts_with(&here)).chain(all.iter().map(|(line, _)| line.as_str())).flat_map(|l| [l, "\n"]).collect();
        if now != before {
            if let Err(e) = std::fs::write(played(), now) {
                // Otherwise it would play again and again.
                return eprintln!("could not note the reactions: {e}");
            }
        }
        let few = fresh.len().saturating_sub(3);
        let faces: Vec<_> = fresh.into_iter().skip(few).map(|(_, (_, emoji, name))| {
            let id = view.people.iter().find(|p| p.name == *name).map(|p| p.id);
            (emoji.clone(), name.clone(), id.and_then(|id| self.core.face(id)))
        }).collect();
        if faces.is_empty() || self.playing.replace(true) {
            return;
        }
        glib::spawn_future_local(glib::clone!(#[strong(rename_to = talk)] self, async move {
            // The picture comes first.
            glib::timeout_future(std::time::Duration::from_millis(900)).await;
            for (emoji, name, face) in faces {
                if talk.picture.get() != picture {
                    break;
                }
                let large = gtk::Label::builder().label(&emoji).build();
                large.add_css_class("cheer-emoji");
                let avatar = adw::Avatar::builder().size(64).text(&name).show_initials(true).halign(gtk::Align::End).valign(gtk::Align::End).build();
                avatar.set_custom_image(face.as_ref());
                let main = gtk::Overlay::builder().child(&large).halign(gtk::Align::Center).valign(gtk::Align::Center).build();
                main.add_overlay(&avatar);
                main.add_css_class("cheer");
                // Large enough for the way up.
                let over = gtk::Overlay::builder().child(&gtk::Box::builder().width_request(360).height_request(480).build()).build();
                for i in 0..6 {
                    let small = gtk::Label::builder().label(&emoji).halign(gtk::Align::Center).valign(gtk::Align::Center).build();
                    small.add_css_class("rise");
                    small.add_css_class(&format!("rise-{i}"));
                    over.add_overlay(&small);
                }
                over.add_overlay(&main);
                talk.stage.append(&over);
                glib::timeout_future(std::time::Duration::from_millis(2_400)).await;
                talk.stage.remove(&over);
            }
            talk.playing.set(false);
        }));
    }

    fn act(self: &Rc<Self>, what: impl FnOnce(&family_album_node::Album) -> Result<(), family_album_node::Failure> + Send + 'static) {
        glib::spawn_future_local(glib::clone!(#[strong(rename_to = talk)] self, async move {
            if let Err(why) = talk.core.run(what).await {
                talk.toasts.add_toast(adw::Toast::new(&why));
            }
            talk.look(talk.picture.get()).await;
        }));
    }

    fn emoji(self: &Rc<Self>, comment: Option<i64>, emoji: &'static str, reactions: &[ReactionView]) -> gtk::Button {
        let reaction = reactions.iter().find(|r| r.emoji == emoji);
        let mine = reaction.is_some_and(|r| r.mine);
        let label = reaction.map_or_else(|| emoji.to_string(), |r| format!("{emoji} {}", r.by.len()));
        let words = tr("Mit {} reagieren", "React with {}").replace("{}", emoji);
        let button = gtk::Button::builder().label(label).tooltip_text(reaction.map_or_else(|| words.clone(), |r| r.by.join(", "))).build();
        button.update_property(&[gtk::accessible::Property::Label(&words)]);
        button.add_css_class("emoji");
        if !mine {
            button.add_css_class("flat");
        }
        button.connect_clicked(glib::clone!(#[weak(rename_to = talk)] self, move |button| {
            if let Some(open) = button.ancestor(gtk::Popover::static_type()).and_downcast::<gtk::Popover>() {
                open.popdown();
            }
            let (picture, chosen) = (talk.picture.get(), if mine { String::new() } else { emoji.to_string() });
            talk.act(move |a| a.react(picture, comment, chosen));
        }));
        button
    }

    fn show(self: &Rc<Self>, picture: i64, comments: &[CommentView], reactions: &[ReactionView]) {
        let now = comments.iter().map(|c| format!("{}{}{}{}", c.id, c.text, c.edited, names(&c.reactions))).chain([picture.to_string(), names(reactions)]).collect::<Vec<_>>().join("\n");
        if self.now.replace(now.clone()) == now {
            return;
        }
        while let Some(old) = self.feelings.first_child() {
            self.feelings.remove(&old);
        }
        for emoji in EMOJIS {
            self.feelings.append(&self.emoji(None, emoji, reactions));
        }
        self.list.remove_all();
        for c in comments {
            self.list.append(&gtk::ListBoxRow::builder().child(&self.comment(c, comments)).activatable(false).build());
        }
        self.faces.set_visible_child_name(if comments.is_empty() { "empty" } else { "all" });
    }

    fn comment(self: &Rc<Self>, c: &CommentView, all: &[CommentView]) -> gtk::Box {
        let words = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(3).hexpand(true).build();
        let by = if c.edited { format!("{} · {}", c.by, tr("bearbeitet", "edited")) } else { c.by.clone() };
        let who = gtk::Label::builder().label(by).xalign(0.).wrap(true).build();
        who.add_css_class("caption-heading");
        words.append(&who);
        if let Some(to) = c.answers.and_then(|id| all.iter().find(|o| o.id == id)) {
            let quote = gtk::Label::builder().label(format!("{}: {}", to.by, to.text.replace('\n', " "))).xalign(0.).ellipsize(gtk::pango::EllipsizeMode::End).build();
            quote.add_css_class("caption");
            quote.add_css_class("dimmed");
            words.append(&quote);
        }
        words.append(&gtk::Label::builder().label(&c.text).xalign(0.).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).selectable(true).build());
        if !c.reactions.is_empty() {
            let chips = gtk::Box::new(gtk::Orientation::Horizontal, 3);
            for emoji in EMOJIS.into_iter().filter(|e| c.reactions.iter().any(|r| r.emoji == *e)) {
                chips.append(&self.emoji(Some(c.id), emoji, &c.reactions));
            }
            words.append(&chips);
        }
        let row = gtk::Box::builder().spacing(12).margin_start(if c.answers.is_some() { 36 } else { 12 }).margin_end(6).margin_top(9).margin_bottom(9).build();
        let face = adw::Avatar::builder().size(32).text(&c.by).show_initials(true).valign(gtk::Align::Start).build();
        face.set_custom_image(self.core.face(c.by_id).as_ref());
        row.append(&face);
        row.append(&words);
        row.append(&self.menu(c));
        row
    }

    fn menu(self: &Rc<Self>, c: &CommentView) -> gtk::MenuButton {
        let (menu, feel, deeds, actions) = (gio::Menu::new(), gio::Menu::new(), gio::Menu::new(), gio::SimpleActionGroup::new());
        let own = gio::MenuItem::new(None, None);
        own.set_attribute_value("custom", Some(&"emojis".to_variant()));
        feel.append_item(&own);
        menu.append_section(None, &feel);
        menu.append_section(None, &deeds);
        let (id, text) = (c.id, c.text.clone());
        let add = |label: String, key: &str, act: Box<dyn Fn(Rc<Self>)>| {
            deeds.append(Some(&label), Some(&format!("comment.{key}")));
            let action = gio::SimpleAction::new(key, None);
            action.connect_activate(glib::clone!(#[weak(rename_to = talk)] self, move |_, _| act(talk)));
            actions.add_action(&action);
        };
        let to = tr("Antwort an {}", "Reply to {}").replace("{}", &c.by);
        add(tr("Antworten", "Reply"), "reply", Box::new(move |talk| {
            // Words begun for something else are not lost by answering.
            if matches!(talk.purpose.get(), Purpose::Edit(_)) {
                talk.entry.buffer().set_text("");
            }
            talk.write(Purpose::Answer(id), &to);
        }));
        if c.may_edit {
            let text = text.clone();
            add(tr("Bearbeiten", "Edit"), "edit", Box::new(move |talk| {
                talk.entry.buffer().set_text(&text);
                talk.write(Purpose::Edit(id), &tr("Bearbeiten", "Edit"));
            }));
        }
        if c.may_delete {
            add(crate::deeds::asks(tr("Löschen", "Delete")), "delete", Box::new(move |talk| {
                let text = text.clone();
                glib::spawn_future_local(async move {
                    let dialog = adw::AlertDialog::new(Some(&tr("Kommentar löschen?", "Delete Comment?")), Some(&text));
                    dialog.add_responses(&[("no", &tr("Abbrechen", "Cancel")), ("yes", &tr("Löschen", "Delete"))]);
                    dialog.set_response_appearance("yes", adw::ResponseAppearance::Destructive);
                    let picture = talk.picture.get();
                    if dialog.choose_future(Some(&talk.window)).await == "yes" {
                        talk.act(move |a| a.delete_comment(picture, id));
                    }
                });
            }));
        }
        let emojis = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        for emoji in EMOJIS {
            emojis.append(&self.emoji(Some(id), emoji, &c.reactions));
        }
        let open = gtk::PopoverMenu::from_model(Some(&menu));
        open.add_child(&emojis, "emojis");
        let button = gtk::MenuButton::builder().icon_name("view-more-symbolic").tooltip_text(tr("Mehr", "More")).popover(&open).valign(gtk::Align::Start).build();
        button.add_css_class("flat");
        button.insert_action_group("comment", Some(&actions));
        button
    }

    fn say(self: &Rc<Self>) {
        let (picture, purpose, text) = (self.picture.get(), self.purpose.get(), written(&self.entry.buffer()));
        if text.is_empty() || self.entry.buffer().char_count() > LONGEST {
            return;
        }
        let what = self.what.text();
        self.entry.buffer().set_text("");
        self.write(Purpose::New, "");
        glib::spawn_future_local(glib::clone!(#[strong(rename_to = talk)] self, async move {
            let said = text.clone();
            let done = talk.core.run(move |a| match purpose {
                Purpose::New => a.comment(picture, said, None),
                Purpose::Answer(to) => a.comment(picture, said, Some(to)),
                Purpose::Edit(comment) => a.edit_comment(picture, comment, said),
            }).await;
            if let Err(why) = done {
                talk.toasts.add_toast(adw::Toast::new(&why));
                // Nothing that was written is lost, unless there is something new already.
                if talk.picture.get() == picture && talk.entry.buffer().char_count() == 0 {
                    talk.entry.buffer().set_text(&text);
                    talk.write(purpose, &what);
                }
            }
            talk.look(talk.picture.get()).await;
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_others_chose() {
        let all = [ReactionView { emoji: "❤️".into(), by: vec!["Mama".into(), "Papa".into()], mine: true }, ReactionView { emoji: "🎉".into(), by: vec!["Lina".into()], mine: false }];
        assert_eq!(cheers(&[], &all, "Mama"), [(0, "❤️".to_string(), "Papa".to_string()), (0, "🎉".to_string(), "Lina".to_string())]);
    }
}
