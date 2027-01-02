//! Says in the window that a newer version is there, and fetches it on a press. Flatpak looks for it and checks the signature.

use crate::{tr, ID};
use adw::prelude::*;
use gtk::{gio, glib};
use std::rc::Rc;

const NAME: &str = "org.freedesktop.portal.Flatpak";
const PATH: &str = "/org/freedesktop/portal/Flatpak";
const MONITOR: &str = "org.freedesktop.portal.Flatpak.UpdateMonitor";
/// Where the newest version is named, by the hash flatpak knows it by.
const NEWEST: &str = "https://amadeus-shift.github.io/leporello/repo/refs/heads/app";
/// How far flatpak is. Nothing to do counts as done: a software centre was faster, and only the start is missing.
const RUNNING: u32 = 0;
const FAILED: u32 = 3;
/// Start the version that is installed now, not the one that is running.
const LATEST: u32 = 2;

async fn call(bus: &gio::DBusConnection, path: &str, interface: &str, method: &str, what: glib::Variant) -> Result<glib::Variant, glib::Error> {
    // Flatpak may ask the person first, and that takes as long as it takes.
    bus.call_future(Some(NAME), path, interface, method, Some(&what), None, gio::DBusCallFlags::NONE, i32::MAX).await
}

fn nothing() -> glib::Variant {
    glib::VariantDict::new(None).end()
}

/// Flatpak first looks after half an hour. Nobody waits that long in front of a window, so the app looks itself when it opens.
fn newer() -> Option<bool> {
    let about = glib::KeyFile::new();
    about.load_from_file("/.flatpak-info", glib::KeyFileFlags::NONE).ok()?;
    let here = |key| about.string("Instance", key).ok();
    let address = format!("{NEWEST}/{ID}/{}/{}", here("arch")?, here("branch")?);
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(20))).build().into();
    let newest = agent.get(&address).call().ok()?.body_mut().with_config().limit(100).read_to_string().ok()?;
    let newest = newest.trim();
    // Anything but a hash is an error page.
    (newest.len() == 64 && newest.bytes().all(|b| b.is_ascii_hexdigit())).then_some(newest != here("app-commit")?)
}

/// Fills the banner as long as the app runs. `failed` tells the person that it did not work.
pub async fn watch(banner: adw::Banner, failed: impl Fn(&str) + 'static) -> Result<(), glib::Error> {
    if std::env::var("FLATPAK_ID").is_ok_and(|id| id == ID) {
        let bus = gio::bus_get_future(gio::BusType::Session).await?;
        let offer = glib::clone!(#[weak] banner, move || {
            banner.set_title(&tr("Eine neue Version ist da", "A new version is here"));
            banner.set_button_label(Some(&tr("Aktualisieren", "Update")));
            banner.set_revealed(true);
        });
        let trouble = Rc::new(glib::clone!(#[strong] offer, move || {
            failed(&tr("Das Aktualisieren hat nicht geklappt", "The update did not work"));
            offer();
        }));
        // Listening before asking, so that nothing gets lost in between.
        let (said, news) = async_channel::unbounded();
        let _listening = bus.subscribe_to_signal(Some(NAME), Some(MONITOR), None, None, None, gio::DBusSignalFlags::NONE, move |signal| {
            let about = glib::VariantDict::new(Some(&signal.parameters.child_value(0)));
            let _ = said.try_send(if signal.signal_name == "Progress" { about.lookup::<u32>("status").ok().flatten() } else { None });
        });
        let monitor = call(&bus, PATH, NAME, "CreateUpdateMonitor", glib::Variant::tuple_from_iter([nothing()])).await?;
        let monitor = monitor.child_value(0).str().unwrap_or_default().to_string();
        banner.connect_button_clicked(glib::clone!(#[strong] bus, #[strong] trouble, move |banner| {
            banner.set_title(&tr("Wird aktualisiert. Leporello öffnet sich danach neu.", "Updating. Leporello then opens again."));
            banner.set_button_label(None);
            glib::spawn_future_local(glib::clone!(#[strong] bus, #[strong] trouble, #[strong] monitor, async move {
                if let Err(why) = call(&bus, &monitor, MONITOR, "Update", glib::Variant::tuple_from_iter(["".to_variant(), nothing()])).await {
                    glib::g_warning!("leporello", "update: {why}");
                    trouble();
                }
            }));
        }));
        glib::spawn_future_local(glib::clone!(#[strong] offer, async move {
            if gio::spawn_blocking(newer).await.ok().flatten() == Some(true) {
                offer();
            }
        }));
        while let Ok(news) = news.recv().await {
            match news {
                None => offer(),
                Some(RUNNING) => {}
                Some(FAILED) => trouble(),
                Some(_) => match again(&bus).await {
                    Ok(()) => gio::Application::default().into_iter().for_each(|app| app.quit()),
                    Err(why) => {
                        glib::g_warning!("leporello", "start: {why}");
                        trouble();
                    }
                },
            }
        }
    }
    Ok(())
}

/// Starts the new version, which waits in `core::wait` until this one has let go of the pictures.
async fn again(bus: &gio::DBusConnection) -> Result<(), glib::Error> {
    let bytes = |text: &str| [text.as_bytes(), &[0]].concat();
    let command = vec![bytes("leporello"), bytes("--again")];
    let none = glib::VariantTy::new("{uh}").expect("valid");
    let what = glib::Variant::tuple_from_iter([bytes("/").to_variant(), command.to_variant(), glib::Variant::array_from_iter_with_type(none, [] as [glib::Variant; 0]), std::collections::HashMap::<String, String>::new().to_variant(), LATEST.to_variant(), nothing()]);
    call(bus, PATH, NAME, "Spawn", what).await.map(|_| ())
}
