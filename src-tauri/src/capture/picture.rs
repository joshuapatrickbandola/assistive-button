//! A captured picture: cropping, naming and saving. No screen access here.

use std::fs::{self, File};
use std::io::{self, BufWriter, ErrorKind};
use std::path::{Path, PathBuf};

/// 8-bit RGBA pixels, top row first, with no padding between rows.
#[derive(Clone, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Picture {
    const BYTES_PER_PIXEL: usize = 4;

    /// The part inside the rectangle, trimmed to the picture. `None` if nothing
    /// of it is inside.
    pub fn crop(&self, x: i32, y: i32, width: u32, height: u32) -> Option<Picture> {
        let clamp = |value: i64, max: u32| value.clamp(0, i64::from(max)) as u32;
        let left = clamp(i64::from(x), self.width);
        let top = clamp(i64::from(y), self.height);
        let right = clamp(i64::from(x) + i64::from(width), self.width);
        let bottom = clamp(i64::from(y) + i64::from(height), self.height);
        if right <= left || bottom <= top {
            return None;
        }
        let row = self.width as usize * Self::BYTES_PER_PIXEL;
        let from = left as usize * Self::BYTES_PER_PIXEL;
        let to = right as usize * Self::BYTES_PER_PIXEL;
        let pixels = (top..bottom)
            .flat_map(|line| {
                let start = line as usize * row;
                self.pixels[start + from..start + to].iter().copied()
            })
            .collect();
        Some(Picture {
            width: right - left,
            height: bottom - top,
            pixels,
        })
    }

    /// Writes a new PNG file; an existing file is never overwritten.
    fn write_png(&self, file: File) -> io::Result<()> {
        let mut encoder = png::Encoder::new(BufWriter::new(file), self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        // Screenshots are saved while the user waits.
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header().map_err(io::Error::other)?;
        writer
            .write_image_data(&self.pixels)
            .map_err(io::Error::other)?;
        writer.finish().map_err(io::Error::other)
    }

    /// Saves as `<stem>.png` in `folder`; see [`new_file`].
    pub fn save(&self, folder: &Path, stem: &str) -> io::Result<PathBuf> {
        let (path, file) = new_file(folder, stem, "png")?;
        if let Err(error) = self.write_png(file) {
            // Do not leave a broken file behind.
            let _ = fs::remove_file(&path);
            return Err(error);
        }
        Ok(path)
    }
}

/// Creates `<stem>.<extension>` in `folder`, creating the folder if needed. If
/// that name is taken a number is added; nothing is ever overwritten.
pub fn new_file(folder: &Path, stem: &str, extension: &str) -> io::Result<(PathBuf, File)> {
    fs::create_dir_all(folder)?;
    for number in 1..1000 {
        let name = if number == 1 {
            format!("{stem}.{extension}")
        } else {
            format!("{stem} ({number}).{extension}")
        };
        let path = folder.join(name);
        match File::create_new(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::from(ErrorKind::AlreadyExists))
}

/// A file name without its extension, such as `Screenshot 2026-11-26 14-05-09`.
pub fn file_stem(kind: &str, [year, month, day, hour, minute, second]: [u16; 6]) -> String {
    format!("{kind} {year:04}-{month:02}-{day:02} {hour:02}-{minute:02}-{second:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each pixel records its own position.
    fn grid(width: u32, height: u32) -> Picture {
        let pixels = (0..height)
            .flat_map(|y| (0..width).flat_map(move |x| [x as u8, y as u8, 0, 255]))
            .collect();
        Picture {
            width,
            height,
            pixels,
        }
    }

    fn corner(picture: &Picture) -> (u8, u8) {
        (picture.pixels[0], picture.pixels[1])
    }

    #[test]
    fn crops_the_requested_rectangle() {
        let part = grid(10, 8).crop(2, 3, 4, 2).unwrap();
        assert_eq!((part.width, part.height), (4, 2));
        assert_eq!(corner(&part), (2, 3));
        assert_eq!(part.pixels.len(), 4 * 2 * 4);
        assert_eq!(&part.pixels[part.pixels.len() - 4..], &[5, 4, 0, 255]);
    }

    #[test]
    fn trims_a_rectangle_that_runs_off_the_picture() {
        let part = grid(10, 8).crop(-5, 6, 8, 100).unwrap();
        assert_eq!((part.width, part.height), (3, 2));
        assert_eq!(corner(&part), (0, 6));
    }

    #[test]
    fn rejects_empty_and_outside_rectangles() {
        assert!(grid(10, 8).crop(3, 3, 0, 5).is_none());
        assert!(grid(10, 8).crop(10, 0, 5, 5).is_none());
        assert!(grid(10, 8).crop(-9, -9, 4, 4).is_none());
    }

    #[test]
    fn saves_a_readable_png_without_overwriting() {
        let folder = std::env::temp_dir().join(format!("ab-picture-{}", std::process::id()));
        let picture = grid(5, 4);
        let first = picture.save(&folder.join("nested"), "Shot").unwrap();
        let second = picture.save(&folder.join("nested"), "Shot").unwrap();
        assert!(first.ends_with("Shot.png") && second.ends_with("Shot (2).png"));

        let decoder = png::Decoder::new(io::BufReader::new(File::open(&first).unwrap()));
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!((info.width, info.height), (5, 4));
        assert!(pixels == picture.pixels);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn file_names_sort_by_time() {
        assert_eq!(
            file_stem("Screenshot", [2026, 1, 5, 9, 7, 3]),
            "Screenshot 2026-01-05 09-07-03"
        );
    }
}
