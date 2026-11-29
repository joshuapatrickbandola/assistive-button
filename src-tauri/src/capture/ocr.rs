//! Reads the text in a picture with the recognition built into Windows. It works
//! offline: nothing leaves the computer.

use super::picture::Picture;
use serde::Serialize;

use crate::report::log_error;

/// Recognition is poor on the small text of a screen, so pictures smaller than
/// this on their longer side are enlarged first.
const SMALL: u32 = 600;
const MEDIUM: u32 = 1500;
/// Windows refuses very small pictures.
const SMALLEST_SIDE: u32 = 48;

/// How much to enlarge a picture, without passing what Windows accepts.
fn enlargement(width: u32, height: u32, largest: u32) -> u32 {
    let longer = width.max(height);
    let wanted = match longer {
        0..SMALL => 3,
        SMALL..MEDIUM => 2,
        _ => 1,
    };
    wanted.min(largest / longer.max(1)).max(1)
}

/// The picture as recognition likes it: large enough, with plain space added
/// around anything tiny.
fn prepare(picture: &Picture, largest: u32) -> Picture {
    picture
        .scaled(enlargement(picture.width, picture.height, largest))
        .padded_to(SMALLEST_SIDE)
}

/// The lines of text found, top to bottom; empty if there are none. `language`
/// is a tag such as `en-US`; empty uses the user's Windows languages.
///
/// The calling thread must be in a multithreaded apartment.
#[cfg(windows)]
pub fn read(picture: &Picture, language: &str) -> Result<String, String> {
    let largest =
        windows::Media::Ocr::OcrEngine::MaxImageDimension().map_err(|error| error.to_string())?;
    if picture.width.max(picture.height) > largest {
        return Err(format!("choose an area smaller than {largest} pixels"));
    }
    recognise(&prepare(picture, largest), language.trim())
}

#[cfg(windows)]
fn recognise(picture: &Picture, language: &str) -> Result<String, String> {
    use windows::Globalization::Language;
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;
    use windows::core::HSTRING;

    let engine = if language.is_empty() {
        OcrEngine::TryCreateFromUserProfileLanguages()
    } else {
        Language::CreateLanguage(&HSTRING::from(language))
            .and_then(|language| OcrEngine::TryCreateFromLanguage(&language))
    }
    .map_err(|_| {
        "Windows has no text recognition for this language. Add it under \
         Settings > Time & language."
            .to_owned()
    })?;

    let mut bgra = picture.pixels.clone();
    bgra.as_chunks_mut::<4>()
        .0
        .iter_mut()
        .for_each(|pixel| pixel.swap(0, 2));

    let lines = (|| -> windows::core::Result<Vec<String>> {
        let writer = DataWriter::new()?;
        writer.WriteBytes(&bgra)?;
        let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
            &writer.DetachBuffer()?,
            BitmapPixelFormat::Bgra8,
            picture.width as i32,
            picture.height as i32,
        )?;
        let result = engine.RecognizeAsync(&bitmap)?.join()?;
        result
            .Lines()?
            .into_iter()
            .map(|line| Ok(line.Text()?.to_string()))
            .collect()
    })()
    .map_err(|error| error.to_string())?;
    Ok(lines.join("\r\n"))
}

#[cfg(not(windows))]
pub fn read(_picture: &Picture, _language: &str) -> Result<String, String> {
    Err("only supported on Windows".into())
}

/// A language Windows can recognise text in.
#[derive(Debug, Serialize)]
pub struct Choice {
    /// Such as `en-US`.
    pub tag: String,
    pub name: String,
}

/// The recognisers installed on this computer.
#[cfg(windows)]
pub fn languages() -> Vec<Choice> {
    use windows::Media::Ocr::OcrEngine;

    let list = || -> windows::core::Result<Vec<Choice>> {
        OcrEngine::AvailableRecognizerLanguages()?
            .into_iter()
            .map(|language| {
                Ok(Choice {
                    tag: language.LanguageTag()?.to_string(),
                    name: language.DisplayName()?.to_string(),
                })
            })
            .collect()
    };
    list().unwrap_or_else(|error| {
        log_error!("could not list the text recognition languages: {error}");
        Vec::new()
    })
}

#[cfg(not(windows))]
pub fn languages() -> Vec<Choice> {
    Vec::new()
}

/// Whether Windows can recognise text in any of the user's languages.
#[cfg(windows)]
pub fn available() -> bool {
    windows::Media::Ocr::OcrEngine::TryCreateFromUserProfileLanguages().is_ok()
}

#[cfg(not(windows))]
pub fn available() -> bool {
    false
}

/// One line for a notice: the start of the text.
pub fn preview(text: &str) -> String {
    const LONGEST: usize = 90;
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= LONGEST {
        line
    } else {
        line.chars().take(LONGEST).chain(['…']).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enlarges_small_pictures_only_as_far_as_windows_allows() {
        assert_eq!(enlargement(300, 40, 10_000), 3);
        assert_eq!(enlargement(900, 500, 10_000), 2);
        assert_eq!(enlargement(1920, 1080, 10_000), 1);
        assert_eq!(enlargement(1400, 100, 2600), 1);
        assert_eq!(enlargement(500, 100, 1200), 2);
    }

    #[test]
    fn previews_are_one_short_line() {
        assert_eq!(preview("first\r\n  second\n"), "first second");
        let long = preview(&"word ".repeat(100));
        assert_eq!(long.chars().count(), 91);
        assert!(long.ends_with('…'));
    }
}
