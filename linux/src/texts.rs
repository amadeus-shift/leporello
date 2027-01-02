//! What the family writes about an album and its days.

use crate::tr;
use crate::window::Shown;
use adw::prelude::*;
use family_album_node::{AlbumView, TextView};
use gtk::glib;
use std::rc::Rc;

/// As many letters as on the phone.
const LONGEST: i32 = 4000;

#[derive(Clone, PartialEq, Default)]
pub struct Words {
    pub text: String,
    pub by: String,
    /// Set if somebody else changed it and the person has not looked at that yet.
    pub before: Option<String>,
}

pub fn of(album: &AlbumView, day: Option<i32>) -> Words {
    album.texts.iter().find(|t| t.day == day).map(|TextView { text, by, before, .. }| Words { text: text.clone(), by: by.clone(), before: before.clone() }).unwrap_or_default()
}

/// The text itself and, for the person who wrote it, a hint that it was changed.
pub fn lines(shown: &Rc<Shown>, album: i64, day: Option<i32>, words: &Words) -> gtk::Box {
    let all = gtk::Box::new(gtk::Orientation::Vertical, 6);
    if !words.text.is_empty() {
        all.append(&gtk::Label::builder().label(&words.text).xalign(0.).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).selectable(true).build());
    }
    if let Some(before) = &words.before {
        let button = gtk::Button::builder().label(tr("{} hat deinen Text angepasst", "{} changed your text").replace("{}", &words.by)).halign(gtk::Align::Start).build();
        let (words, before) = (words.clone(), before.clone());
        button.connect_clicked(glib::clone!(#[weak] shown, move |_| changed(&shown, album, day, &words, before.clone())));
        all.append(&button);
    }
    all
}

pub fn edit(album: i64, day: Option<i32>, title: &str, words: &Words, shown: &Rc<Shown>) -> gtk::Button {
    let tip = if words.text.is_empty() { tr("Text schreiben", "Write Text") } else { tr("Text bearbeiten", "Edit Text") };
    let button = gtk::Button::builder().icon_name("document-edit-symbolic").tooltip_text(tip).valign(gtk::Align::Center).build();
    button.add_css_class("flat");
    let (title, text) = (title.to_string(), words.text.clone());
    button.connect_clicked(glib::clone!(#[weak] shown, move |_| write(&shown, album, day, &title, text.clone())));
    button
}

pub fn write(shown: &Rc<Shown>, album: i64, day: Option<i32>, title: &str, before: String) {
    let (dialog, group, done) = crate::start::form(title, &tr("Fertig", "Done"));
    let view = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).top_margin(12).bottom_margin(12).left_margin(12).right_margin(12).accepts_tab(false).build();
    view.update_property(&[gtk::accessible::Property::Label(&tr("Text", "Text"))]);
    let text = view.buffer();
    text.set_text(&before);
    let scroll = gtk::ScrolledWindow::builder().child(&view).height_request(340).hscrollbar_policy(gtk::PolicyType::Never).overflow(gtk::Overflow::Hidden).build();
    scroll.add_css_class("card");
    scroll.add_css_class("write");
    dialog.set_content_width(680);
    group.add(&scroll);
    let now = |b: &gtk::TextBuffer| b.text(&b.start_iter(), &b.end_iter(), false).trim().to_string();
    text.connect_changed(glib::clone!(#[weak] done, #[strong] before, move |t| done.set_sensitive(t.char_count() <= LONGEST && now(t) != before)));
    done.connect_clicked(glib::clone!(#[strong] shown, #[weak] dialog, move |done| {
        done.set_sensitive(false);
        let words = now(&text);
        glib::spawn_future_local(glib::clone!(#[strong] shown, #[strong] dialog, #[strong] done, async move {
            if shown.tell(shown.core.run(move |a| a.write(album, day, words)).await).is_some() {
                shown.refresh().await;
                dialog.close();
            } else {
                done.set_sensitive(true);
            }
        }));
    }));
    dialog.set_focus(Some(&view));
    dialog.present(Some(&shown.window));
}

fn changed(shown: &Rc<Shown>, album: i64, day: Option<i32>, words: &Words, before: String) {
    let marked = changes(&before, &words.text).iter().map(|(word, change)| {
        let word = glib::markup_escape_text(word);
        match change {
            0 => word.to_string(),
            1 => format!("<b><u>{word}</u></b>"),
            _ => format!("<s>{word}</s>"),
        }
    }).collect::<Vec<_>>().join(" ");
    let dialog = adw::AlertDialog::builder().heading(tr("Änderungen von {}", "Changes by {}").replace("{}", &words.by)).body(marked).body_use_markup(true).close_response("later").default_response("fine").build();
    dialog.add_responses(&[("back", &tr("Mein Text zurück", "Restore My Text")), ("fine", &tr("In Ordnung", "Fine"))]);
    dialog.set_response_appearance("fine", adw::ResponseAppearance::Suggested);
    glib::spawn_future_local(glib::clone!(#[strong] shown, async move {
        let answer = dialog.choose_future(Some(&shown.window)).await;
        if answer == "later" {
            return;
        }
        let back = answer == "back";
        shown.tell(shown.core.run(move |a| {
            if back {
                a.write(album, day, before)?;
            }
            a.text_seen(album, day)
        }).await);
        shown.refresh().await;
    }));
}

/// Word by word: 0 stayed, 1 is new, -1 is gone.
fn changes<'a>(before: &'a str, after: &'a str) -> Vec<(&'a str, i8)> {
    let (a, b): (Vec<_>, Vec<_>) = (before.split_whitespace().collect(), after.split_whitespace().collect());
    let mut common = vec![vec![0u16; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            common[i][j] = if a[i] == b[j] { common[i + 1][j + 1] + 1 } else { common[i + 1][j].max(common[i][j + 1]) };
        }
    }
    let (mut i, mut j, mut all) = (0, 0, vec![]);
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            all.push((a[i], 0));
            (i, j) = (i + 1, j + 1);
        } else if j == b.len() || i < a.len() && common[i + 1][j] >= common[i][j + 1] {
            all.push((a[i], -1));
            i += 1;
        } else {
            all.push((b[j], 1));
            j += 1;
        }
    }
    all
}

#[cfg(test)]
mod tests {
    #[test]
    fn words_that_changed() {
        assert_eq!(super::changes("am See gebadet", "am Fluss gebadet heute"), [("am", 0), ("See", -1), ("Fluss", 1), ("gebadet", 0), ("heute", 1)]);
        assert_eq!(super::changes("", "neu"), [("neu", 1)]);
        assert_eq!(super::changes("alt", ""), [("alt", -1)]);
    }
}
