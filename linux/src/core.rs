//! Between the window and the part that syncs. Nothing here may hold up the window.

use adw::prelude::*;
use family_album_node::{Album, Failure, Listener, NewPicture, PictureView, View};
use gtk::{gdk, gio, glib};
use std::io::{Cursor, Read, Write};
use std::os::fd::IntoRawFd;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const BOOTSTRAP: &str = "https://relay2.volla.tech";
const RELAY: &str = "https://iroh-relay.volla.tech";
/// Shorter side of a preview, as on the phone.
const PREVIEW: u32 = 400;

pub type Result<T> = std::result::Result<T, String>;

struct Bell(async_channel::Sender<()>);

impl Listener for Bell {
    fn changed(&self) {
        let _ = self.0.try_send(());
    }
}

#[derive(Clone)]
pub struct Core {
    pub album: Arc<Album>,
    _lock: Arc<std::fs::File>,
}

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn key(dir: &Path) -> Result<Vec<u8>> {
    let file = dir.join("key");
    if let Ok(key) = std::fs::read(&file) {
        return if key.len() == 32 { Ok(key) } else { Err(format!("{} is damaged", file.display())) };
    }
    let mut key = [0; 32];
    getrandom::fill(&mut key).map_err(text)?;
    // Under its final name only once it is complete.
    let part = dir.join("key.part");
    let mut out = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&part).map_err(text)?;
    out.write_all(&key).and_then(|_| out.sync_all()).and_then(|_| std::fs::rename(&part, &file)).map_err(text)?;
    Ok(key.to_vec())
}

/// Whoever holds this file has the pictures open.
fn lock() -> Result<std::fs::File> {
    let dir = glib::user_data_dir().join("leporello");
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir).map_err(text)?;
    std::fs::OpenOptions::new().write(true).create(true).truncate(false).mode(0o600).open(dir.join("lock")).map_err(text)
}

/// Until the version before is gone, at most half a minute.
pub fn wait() {
    let Ok(lock) = lock() else { return };
    for _ in 0..60 {
        // The name on the bus goes a moment after the file, so one more round follows.
        let free = lock.try_lock().is_ok();
        std::thread::sleep(std::time::Duration::from_millis(500));
        if free {
            return;
        }
    }
}

impl Core {
    /// Takes seconds. The receiver hears of every change.
    pub fn open() -> Result<(Self, async_channel::Receiver<()>)> {
        let dir: PathBuf = glib::user_data_dir().join("leporello");
        let lock = lock()?;
        lock.try_lock().map_err(|_| crate::tr("Leporello läuft schon ohne Fenster.", "Leporello is running already without a window."))?;
        let server = |name: &str, usual: &str| std::env::var(name).unwrap_or_else(|_| usual.into());
        let (bell, rings) = async_channel::bounded(1);
        let album = Album::open(
            dir.join("data").to_string_lossy().into(), key(&dir)?,
            server("LEPORELLO_BOOTSTRAP", BOOTSTRAP), server("LEPORELLO_RELAY", RELAY), Arc::new(Bell(bell)),
        ).map_err(text)?;
        Ok((Self { album, _lock: Arc::new(lock) }, rings))
    }

    /// Does something with the family away from the window.
    pub async fn run<T: Send + 'static>(&self, what: impl FnOnce(&Album) -> std::result::Result<T, Failure> + Send + 'static) -> Result<T> {
        let album = self.album.clone();
        gio::spawn_blocking(move || what(&album).map_err(text)).await.map_err(|_| "stopped".to_string())?
    }

    pub async fn view(&self) -> Result<View> {
        self.run(|a| Ok(a.view())).await
    }

    pub async fn preview(&self, picture: i64) -> Option<gdk::Texture> {
        let album = self.album.clone();
        let pixels = gio::spawn_blocking(move || {
            let bytes = album.preview(picture).ok()??;
            Some(image::load_from_memory(&bytes).ok()?.to_rgba8())
        }).await.ok()??;
        Some(texture(pixels))
    }

    /// The picture of a person in the family being shown.
    pub fn face(&self, person: i64) -> Option<gdk::Texture> {
        face_texture(&self.album.face(person)?)
    }

    /// The whole original. None as long as it has not arrived completely.
    pub async fn original(&self, picture: &PictureView) -> Option<glib::Bytes> {
        let (album, id, len) = (self.album.clone(), picture.id, picture.bytes);
        let bytes = gio::spawn_blocking(move || {
            let mut all = Vec::new();
            while (all.len() as u64) < len {
                let some = album.read(id, all.len() as u64, (len - all.len() as u64).min(4_000_000) as u32).ok()?;
                if some.is_empty() {
                    return None;
                }
                all.extend(some);
            }
            Some(all)
        }).await.ok()??;
        Some(glib::Bytes::from_owned(bytes))
    }

    /// True as soon as the whole original has arrived.
    pub async fn arrived(&self, picture: i64) -> bool {
        self.run(move |a| a.progress(picture)).await.is_ok_and(|p| p.all > 0 && p.here == p.all)
    }

    /// Writes the original into a file, piece by piece because videos can be larger than the memory.
    pub async fn save(&self, picture: &PictureView, to: &gio::File) -> Result<()> {
        let out = to.replace_future(None, false, gio::FileCreateFlags::NONE, glib::Priority::DEFAULT).await.map_err(text)?;
        let (id, len) = (picture.id, picture.bytes);
        let mut at = 0;
        let whole = loop {
            if at >= len {
                break Ok(());
            }
            let some = match self.run(move |a| a.read(id, at, (len - at).min(4_000_000) as u32)).await {
                Ok(some) if !some.is_empty() => some,
                Ok(_) => break Err(crate::tr("Das Original ist noch nicht ganz da.", "The original has not arrived completely yet.")),
                Err(why) => break Err(why),
            };
            at += some.len() as u64;
            if let Err((_, e)) = out.write_all_future(some, glib::Priority::DEFAULT).await {
                break Err(text(e));
            }
        };
        if whole.is_err() {
            // Closed like this, half a file does not take the place of anything.
            let stop = gio::Cancellable::new();
            stop.cancel();
            let _ = out.close(Some(&stop));
            return whole;
        }
        out.close_future(glib::Priority::DEFAULT).await.map_err(text)
    }

    /// False if it was there already.
    pub async fn add(&self, family: i64, album: Option<i64>, file: PathBuf) -> Result<bool> {
        self.run(move |a| {
            let new = describe(&file).map_err(|e| Failure::Internal(e))?;
            let file = std::fs::File::open(&file).map_err(|e| Failure::Internal(text(e)))?;
            a.add(family, album, file.into_raw_fd(), new)
        }).await
    }
}

/// A picture the right way up. What Rust cannot read, like HEIC, is left to the loaders of GNOME.
fn decode(bytes: &[u8]) -> Option<image::DynamicImage> {
    use image::ImageDecoder;
    let own = || {
        let mut decoder = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?.into_decoder().ok()?;
        let turned = decoder.orientation().ok()?;
        let mut picture = image::DynamicImage::from_decoder(decoder).ok()?;
        picture.apply_orientation(turned);
        Some(picture)
    };
    own().or_else(|| {
        let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from(bytes));
        let picture = gtk::gdk_pixbuf::Pixbuf::from_stream(&stream, gio::Cancellable::NONE).ok()?;
        let picture = picture.apply_embedded_orientation().unwrap_or(picture);
        let (width, height, channels) = (picture.width() as usize, picture.height() as usize, picture.n_channels() as usize);
        let all = picture.read_pixel_bytes();
        let rows: Vec<u8> = all.chunks(picture.rowstride() as usize).take(height).flat_map(|row| row[..width * channels].iter().copied()).collect();
        if channels == 4 {
            image::RgbaImage::from_raw(width as u32, height as u32, rows).map(Into::into)
        } else {
            image::RgbImage::from_raw(width as u32, height as u32, rows).map(Into::into)
        }
    })
}

/// An original as something to paint.
pub async fn paint(bytes: glib::Bytes) -> Option<gdk::Texture> {
    gio::spawn_blocking(move || {
        let picture = decode(&bytes)?;
        let (width, height) = (picture.width() as i32, picture.height() as i32);
        let (format, channels, pixels) = if picture.color().has_alpha() { (gdk::MemoryFormat::R8g8b8a8, 4, picture.into_rgba8().into_raw()) } else { (gdk::MemoryFormat::R8g8b8, 3, picture.into_rgb8().into_raw()) };
        Some(gdk::MemoryTexture::new(width, height, format, &glib::Bytes::from_owned(pixels), width as usize * channels).upcast())
    }).await.ok()?
}

/// When it was taken, as a clock there showed it.
fn taken(file: &Path) -> Option<i64> {
    let mut reader = std::io::BufReader::new(std::fs::File::open(file).ok()?);
    let exif = exif::Reader::new().read_from_container(&mut reader).ok()?;
    // Empty or impossible ones are passed over, like in the Android app.
    [exif::Tag::DateTimeOriginal, exif::Tag::DateTimeDigitized, exif::Tag::DateTime].into_iter().find_map(|tag| {
        let exif::Value::Ascii(ref lines) = exif.get_field(tag, exif::In::PRIMARY)?.value else { return None };
        let time = exif::DateTime::from_ascii(lines.first()?).ok()?;
        let day = chrono::NaiveDate::from_ymd_opt(time.year.into(), time.month.into(), time.day.into())?;
        Some(day.and_hms_opt(time.hour.into(), time.minute.into(), time.second.into())?.and_utc().timestamp())
    })
}

/// Messengers take the time out of a picture, but often leave the day in its name: IMG-20260804-WA0003.jpg.
fn day_in_name(file: &Path) -> Option<i64> {
    let name = file.file_stem()?.to_str()?;
    let digits = |s: &str, n: usize| s.get(..n).filter(|d| d.bytes().all(|b| b.is_ascii_digit())).map(str::to_owned);
    name.char_indices().filter(|(at, _)| !name[..*at].ends_with(|c: char| c.is_ascii_digit())).find_map(|(at, _)| {
        let rest = &name[at..];
        let year = digits(rest, 4).filter(|y| y.starts_with("19") || y.starts_with("20"))?;
        let gap = rest[4..].chars().next().filter(|c| "-_.".contains(*c)).map_or("", |_| &rest[4..5]);
        let rest = rest[4..].strip_prefix(gap)?;
        let month = digits(rest, 2)?;
        let rest = rest[2..].strip_prefix(gap)?;
        let day = digits(rest, 2)?;
        if rest[2..].starts_with(|c: char| c.is_ascii_digit()) { return None; }
        let day = chrono::NaiveDate::from_ymd_opt(year.parse().ok()?, month.parse().ok()?, day.parse().ok()?)?;
        (day <= chrono::Local::now().date_naive()).then(|| day.and_hms_opt(12, 0, 0).map(|d| d.and_utc().timestamp()))?
    })
}

fn texture(pixels: image::RgbaImage) -> gdk::Texture {
    let (width, height) = pixels.dimensions();
    let bytes = glib::Bytes::from_owned(pixels.into_raw());
    gdk::MemoryTexture::new(width as i32, height as i32, gdk::MemoryFormat::R8g8b8a8, &bytes, width as usize * 4).upcast()
}

/// None if it is no picture or one far too large, whoever sent it.
pub fn face_texture(bytes: &[u8]) -> Option<gdk::Texture> {
    let size = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?.into_dimensions().ok()?;
    (size.0 <= 1024 && size.1 <= 1024).then(|| image::load_from_memory(bytes).ok()).flatten().map(|p| texture(p.to_rgba8()))
}

/// The middle of a picture, small and without anything the camera wrote into it.
pub fn face_of(file: &Path) -> Option<Vec<u8>> {
    let picture = decode(&std::fs::read(file).ok()?)?;
    let side = picture.width().min(picture.height());
    let small = picture.crop_imm((picture.width() - side) / 2, (picture.height() - side) / 2, side, side).thumbnail_exact(384, 384).into_rgb8();
    [85, 60, 30].into_iter().find_map(|quality| {
        let mut out = Cursor::new(Vec::new());
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality).encode_image(&small).ok()?;
        Some(out.into_inner()).filter(|o| o.len() <= 100_000)
    })
}

fn describe(file: &Path) -> Result<NewPicture> {
    let mut start = vec![0; 4096];
    let len = std::fs::File::open(file).and_then(|mut f| f.read(&mut start)).map_err(text)?;
    let (kind, _) = gio::content_type_guess(Some(file), &start[..len]);
    let mime = gio::content_type_get_mime_type(&kind).unwrap_or_default().to_string();
    let unreadable = || crate::tr("Dieses Format lässt sich hier nicht lesen.", "This format cannot be read here.");
    let (picture, time, video_seconds) = if mime.starts_with("video/") {
        let video = crate::video::look(file).ok_or_else(unreadable)?;
        (video.frame, video.taken, Some(video.seconds))
    } else {
        (std::fs::read(file).map_err(text).map(|b| decode(&b))?.ok_or_else(unreadable)?, taken(file), None)
    };
    let (width, height) = (picture.width(), picture.height());
    // The middle of it; panoramas would otherwise become large in one direction.
    let scale = PREVIEW as f64 / width.min(height) as f64;
    let size = |side: u32| ((side as f64 * scale) as u32).clamp(1, PREVIEW * 2);
    let (w, h) = (size(width), size(height));
    let cut = |side: u32, shown: u32| ((shown as f64 / scale) as u32).clamp(1, side);
    let (cw, ch) = (cut(width, w), cut(height, h));
    let small = picture.crop_imm((width - cw) / 2, (height - ch) / 2, cw, ch).thumbnail_exact(w, h).into_rgb8();
    let mut preview = Cursor::new(Vec::new());
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut preview, 80).encode_image(&small).map_err(text)?;
    let changed = || {
        let time = std::fs::metadata(file).and_then(|m| m.modified()).unwrap_or_else(|_| std::time::SystemTime::now());
        chrono::DateTime::<chrono::Local>::from(time).naive_local().and_utc().timestamp()
    };
    Ok(NewPicture { preview: preview.into_inner(), taken: time.or_else(|| day_in_name(file)).unwrap_or_else(changed), width, height, video_seconds, mime })
}

/// The text in a picture of an invitation.
pub fn code_in(file: &Path) -> Option<String> {
    let picture = image::open(file).ok()?.to_luma8();
    family_album_node::code::read(&picture, picture.width(), picture.height())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(name: &str) -> Option<String> {
        day_in_name(Path::new(name)).map(|t| chrono::DateTime::from_timestamp(t, 0).unwrap().format("%Y-%m-%d").to_string())
    }

    #[test]
    fn a_picture_without_its_end() {
        let whole = image::RgbImage::from_fn(640, 480, |x, y| image::Rgb([x as u8, y as u8, (x * y) as u8]));
        let mut file = Cursor::new(Vec::new());
        image::codecs::jpeg::JpegEncoder::new(&mut file).encode_image(&whole).unwrap();
        let file = file.into_inner();
        for missing in [2, 2000] {
            assert_eq!(decode(&file[..file.len() - missing]).map(|p| p.width()), Some(640), "{missing} bytes missing");
        }
    }

    #[test]
    fn the_day_in_a_name() {
        for name in ["IMG-20260804-WA0003.jpg", "signal-2026-08-04-12-30-11-123.jpg", "PXL_20260804_101112123.jpg", "Screenshot_2026.08.04.png", "20260804.jpg", "Zürich 2026-08-04.jpg"] {
            assert_eq!(day(name).as_deref(), Some("2026-08-04"), "{name}");
        }
        for name in ["1000000123.jpg", "IMG_2026.jpg", "20261341.jpg", "120260804.jpg", "2026-0804.jpg", "20990101.jpg", "Ferien.jpg"] {
            assert_eq!(day(name), None, "{name}");
        }
    }

    /// The day comes from the camera, whenever the file was copied here.
    #[test]
    fn the_day_the_camera_wrote() {
        let file = std::env::temp_dir().join(format!("leporello-{}-20200101.jpg", std::process::id()));
        // A little JPEG with nothing but DateTimeOriginal.
        let mut tiff = b"MM\0*\0\0\0\x08\0\x01\x87\x69\0\x04\0\0\0\x01\0\0\0\x1a\0\0\0\0".to_vec();
        tiff.extend(b"\0\x01\x90\x03\0\x02\0\0\0\x14\0\0\0\x2c\0\0\0\0");
        tiff.extend(b"2019:07:14 18:30:05\0");
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut jpeg).encode_image(&image::RgbImage::new(40, 40)).unwrap();
        let mut bytes = b"\xff\xd8\xff\xe1".to_vec();
        bytes.extend((tiff.len() as u16 + 8).to_be_bytes());
        bytes.extend(b"Exif\0\0");
        bytes.extend(&tiff);
        bytes.extend(&jpeg[2..]);
        std::fs::write(&file, &bytes).unwrap();
        let new = describe(&file);
        std::fs::remove_file(&file).unwrap();
        assert_eq!(chrono::DateTime::from_timestamp(new.unwrap().taken, 0).unwrap().to_string(), "2019-07-14 18:30:05 UTC");
    }
}
