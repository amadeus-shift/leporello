//! Leporello for GNOME.

mod code;
mod core;
mod deeds;
mod gallery;
mod people;
mod quiet;
mod start;
mod talk;
mod texts;
mod languages;
mod update;
mod video;
mod window;
mod zoom;

use adw::prelude::*;
use gtk::{gio, glib};
use std::collections::HashMap;

pub const ID: &str = "io.github.amadeus_shift.leporello";

/// What the desktop is set to: German is in the code, English too, everything else comes from `lang/`.
pub fn tr(de: &str, en: &str) -> String {
    static WORDS: std::sync::OnceLock<Option<HashMap<&str, String>>> = std::sync::OnceLock::new();
    let words = WORDS.get_or_init(|| {
        let code = glib::language_names().iter().map(|l| l.split(['.', '@']).next().unwrap_or_default().to_string()).find_map(|l| language(&l))?;
        let table = languages::LANGUAGES.iter().find(|(c, _)| *c == code)?.1;
        Some(table.lines().filter_map(|l| l.split_once('\t')).map(|(en, own)| (en, own.replace("\\n", "\n"))).collect())
    });
    match words {
        Some(words) => words.get(en).cloned().unwrap_or_else(|| en.into()),
        None if glib::language_names().iter().find(|l| language(l.split(['.', '@']).next().unwrap_or_default()).is_some()).is_some_and(|l| l.starts_with("de")) => de.into(),
        None => en.into(),
    }
}

/// The name of our table for a locale like `pt_BR`, if there is one. `de` and `en` need none.
fn language(locale: &str) -> Option<&'static str> {
    let short = locale.split('_').next().unwrap_or_default();
    let code = match (locale, short) {
        ("zh_TW" | "zh_HK" | "zh_MO", _) => "zh-Hant",
        (_, "no" | "nn") => "nb",
        (_, "iw") => "he",
        (_, "in") => "id",
        (_, "tl") => "fil",
        (_, "de") => return Some("de"),
        (_, "en" | "C" | "POSIX") => return Some("en"),
        _ => short,
    };
    languages::LANGUAGES.iter().map(|(c, _)| *c).find(|c| *c == code)
}

fn main() -> glib::ExitCode {
    let app = adw::Application::builder().application_id(ID).build();
    app.connect_startup(|app| {
        let quit = gio::ActionEntry::builder("quit").activate(|app: &adw::Application, _, _| app.quit()).build();
        let about = gio::ActionEntry::builder("about").activate(|app: &adw::Application, _, _| about(app)).build();
        app.add_action_entries([quit, about]);
        let style = gtk::CssProvider::new();
        style.load_from_string(include_str!("../data/style.css"));
        if let Some(display) = gtk::gdk::Display::default() {
            gtk::style_context_add_provider_for_display(&display, &style, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        }
        app.set_accels_for_action("app.quit", &["<Control>q"]);
        app.set_accels_for_action("win.add", &["<Control>o"]);
        app.set_accels_for_action("win.album", &["<Control>n"]);
        app.set_accels_for_action("win.search", &["<Control>f"]);
        app.set_accels_for_action("win.shortcuts", &["<Control>question"]);
        app.set_accels_for_action("window.close", &["<Control>w"]);
    });
    app.connect_activate(|app| match app.active_window() {
        Some(window) => window.present(),
        None => window::open(app),
    });
    app.add_main_option("background", glib::Char::from(0), glib::OptionFlags::NONE, glib::OptionArg::None, "Start without a window", None);
    app.add_main_option("again", glib::Char::from(0), glib::OptionFlags::HIDDEN, glib::OptionArg::None, "Start after an update", None);
    app.connect_handle_local_options(|_, options| {
        if options.contains("again") {
            core::wait();
        }
        quiet::QUIET.store(options.contains("background"), std::sync::atomic::Ordering::Relaxed);
        std::ops::ControlFlow::Continue(())
    });
    app.run()
}

fn about(app: &adw::Application) {
    adw::AboutDialog::builder()
        .application_name("Leporello")
        .application_icon(ID)
        .version(env!("CARGO_PKG_VERSION"))
        .comments(tr("Eure Fotos, nur auf euren Geräten.", "Your photos, only on your devices."))
        .website("https://amadeus-shift.github.io/leporello/")
        .issue_url("https://github.com/amadeus-shift/leporello/issues")
        .developer_name("amadeus-shift")
        .license_type(gtk::License::Gpl30Only)
        .build()
        .present(app.active_window().as_ref());
}
