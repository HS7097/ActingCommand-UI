// SPDX-License-Identifier: GPL-3.0-only
//! #524 509s, as the owner asked on 12-12: a picture of hers behind the cards of the flat skin's
//! light and dark, in place of the gradient; black and the Win7 Aero skin draw none. The
//! coordinator's ruling of the same day: the file is read only as it is picked and at the start,
//! off the event loop's thread, up to a size, and within a time; it is scaled down to what a
//! window can show; a picture that cannot be had leaves the gradient, and says why. Its path is
//! kept only in the settings file (`crate::settings`).
//!
//! A read is one thread's: it reads the file whole, decodes it (the formats the dialog offers),
//! and scales it down (`acui_model::scheme::fit_within`), then hands the pixels to the event
//! loop, which makes them an image there (`crate::ui`).

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use acui_model::scheme::fit_within;
use image::imageops::FilterType;
use slint::{Rgba8Pixel, SharedPixelBuffer};

use crate::launcher::spawn_worker;
use crate::strings::{fill, Labels};

// By the settings file (`acui_model::tuning`): the largest file read, `backdrop_max_mb`, 40 MiB, so
// that a photo straight from a camera fits; how long a read may take before the gradient stays and
// the read's answer is let go, `backdrop_load_seconds`, 10 s; and the longest side the picture is
// kept at, `backdrop_max_side_px`, 2560 px (`acui_model::scheme::PICTURE_MAX_SIDE`).

/// How long a read may take before the gradient stays and the read's answer is let go.
pub fn load_timeout() -> Duration {
    acui_model::tuning::get().backdrop_load()
}

/// The thread that reads it, and what its lines in the technical log are under.
pub const THREAD: &str = "acui-backdrop";

/// Why no picture shows, in the console's words; the detail, for the log and the line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// The file could not be read: the system's words.
    Unreadable(String),
    /// Over `backdrop_max_mb`: its size in MB.
    TooLarge(u64),
    /// Not a picture the console decodes: the decoder's words.
    NotAPicture(String),
    /// No answer within `backdrop_load_seconds` ([`load_timeout`]).
    TooSlow,
    /// The system's dialog could not be shown: its words.
    Dialog(String),
    /// The thread that reads it could not start: the system's words.
    NoThread(String),
}

impl Trouble {
    /// The line at the top of the windows, in the language shown.
    pub fn text(&self, labels: &Labels) -> String {
        let why = match self {
            Self::Unreadable(error) => fill(labels.backdrop_unreadable, &[error]),
            Self::TooLarge(megabytes) => fill(
                labels.backdrop_too_large,
                &[&megabytes.to_string(), &acui_model::tuning::get().backdrop_max_mb().to_string()],
            ),
            Self::NotAPicture(error) => fill(labels.backdrop_not_a_picture, &[error]),
            Self::TooSlow => fill(labels.backdrop_too_slow, &[&load_timeout().as_secs().to_string()]),
            Self::Dialog(error) => fill(labels.backdrop_dialog_failed, &[error]),
            Self::NoThread(error) => fill(labels.backdrop_no_thread, &[error]),
        };
        fill(labels.backdrop_failed, &[&why])
    }
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(error) => write!(f, "the file could not be read: {error}"),
            Self::TooLarge(megabytes) => write!(f, "the file is {megabytes} MB, over the limit"),
            Self::NotAPicture(error) => write!(f, "the file is not a picture read here: {error}"),
            Self::TooSlow => write!(f, "no answer within {} s", load_timeout().as_secs()),
            Self::Dialog(error) => write!(f, "the file dialog could not be shown: {error}"),
            Self::NoThread(error) => write!(f, "the thread that reads it did not start: {error}"),
        }
    }
}

/// Reads `path` on a thread of its own, and hands `landed` what came of it, on that thread: the
/// caller posts it to the event loop. A thread that cannot start is said at once.
pub fn load(
    path: PathBuf,
    landed: impl FnOnce(Result<SharedPixelBuffer<Rgba8Pixel>, Trouble>) + Send + 'static,
) -> Result<(), Trouble> {
    spawn_worker(THREAD, move || landed(read(&path)))
        .map_err(|error| Trouble::NoThread(error.to_string()))
}

/// The picture at `path`, decoded and scaled down.
fn read(path: &Path) -> Result<SharedPixelBuffer<Rgba8Pixel>, Trouble> {
    let bytes = std::fs::metadata(path).map_err(|error| Trouble::Unreadable(error.to_string()))?.len();
    if bytes > acui_model::tuning::get().backdrop_max_bytes() {
        return Err(Trouble::TooLarge(bytes.div_ceil(1024 * 1024)));
    }
    let data = std::fs::read(path).map_err(|error| Trouble::Unreadable(error.to_string()))?;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(data))
        .with_guessed_format()
        .map_err(|error| Trouble::Unreadable(error.to_string()))?;
    let mut limits = image::Limits::default();
    // Room for a decoded picture of the largest file a camera writes, and no more.
    limits.max_image_width = Some(20_000);
    limits.max_image_height = Some(20_000);
    limits.max_alloc = Some(1024 * 1024 * 1024);
    reader.limits(limits);
    let decoded = reader.decode().map_err(|error| Trouble::NotAPicture(error.to_string()))?;
    let max_side = acui_model::tuning::get().backdrop_max_side_px();
    let (width, height) = fit_within(decoded.width(), decoded.height(), max_side);
    let fitted = if (width, height) == (decoded.width(), decoded.height()) {
        decoded
    } else {
        decoded.resize_exact(width, height, FilterType::Triangle)
    };
    let (width, height) = (fitted.width(), fitted.height());
    let rgba = fitted.into_rgba8().into_raw();
    let mut pixels = SharedPixelBuffer::<Rgba8Pixel>::new(width, height);
    pixels.make_mut_bytes().copy_from_slice(&rgba);
    Ok(pixels)
}
