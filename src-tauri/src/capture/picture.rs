//! A captured picture: cropping, naming and saving. No screen access here.

use std::fs::{self, File};
use std::io::{self, BufWriter, ErrorKind, Write};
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

    /// `factor` times as large each way, blending between neighbouring pixels so
    /// that edges stay smooth.
    pub fn scaled(&self, factor: u32) -> Picture {
        if factor <= 1 {
            return self.clone();
        }
        let (width, height) = (self.width * factor, self.height * factor);
        // Where a new pixel's centre falls among the old ones.
        let source = |new: u32, size: u32| {
            let at = ((new as f32 + 0.5) / factor as f32 - 0.5).clamp(0.0, (size - 1) as f32);
            let low = at as u32;
            (low, (low + 1).min(size - 1), at - low as f32)
        };
        let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
        for y in 0..height {
            let (top, bottom, down) = source(y, self.height);
            for x in 0..width {
                let (left, right, across) = source(x, self.width);
                for channel in 0..4 {
                    let get = |x: u32, y: u32| {
                        let at = (y * self.width + x) as usize * Self::BYTES_PER_PIXEL;
                        f32::from(self.pixels[at + channel])
                    };
                    let upper = get(left, top) + (get(right, top) - get(left, top)) * across;
                    let lower =
                        get(left, bottom) + (get(right, bottom) - get(left, bottom)) * across;
                    pixels.push((upper + (lower - upper) * down).round() as u8);
                }
            }
        }
        Picture {
            width,
            height,
            pixels,
        }
    }

    /// At least `side` pixels each way, filling any added space with the colour of
    /// the top-left pixel, which is usually the background.
    pub fn padded_to(&self, side: u32) -> Picture {
        let (width, height) = (self.width.max(side), self.height.max(side));
        if (width, height) == (self.width, self.height) {
            return self.clone();
        }
        let fill = &self.pixels[..Self::BYTES_PER_PIXEL];
        let mut pixels = fill.repeat(width as usize * height as usize);
        let row = self.width as usize * Self::BYTES_PER_PIXEL;
        for (line, source) in self.pixels.chunks_exact(row).enumerate() {
            let at = line * width as usize * Self::BYTES_PER_PIXEL;
            pixels[at..at + row].copy_from_slice(source);
        }
        Picture {
            width,
            height,
            pixels,
        }
    }

    /// No larger than the given size, keeping the shape. Each new pixel is the
    /// average of those it covers.
    pub fn shrunk_to(&self, max_width: u32, max_height: u32) -> Picture {
        let factor = (f64::from(max_width) / f64::from(self.width))
            .min(f64::from(max_height) / f64::from(self.height));
        if factor >= 1.0 {
            return self.clone();
        }
        let fit = |side: u32| ((f64::from(side) * factor).round() as u32).max(1);
        let (width, height) = (fit(self.width), fit(self.height));
        // The old pixels that new pixel `at` covers, along one side.
        let covered = |at: u32, new: u32, old: u32| {
            let edge = |i: u32| (u64::from(i) * u64::from(old) / u64::from(new)) as u32;
            edge(at)..edge(at + 1).max(edge(at) + 1)
        };
        let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
        for y in 0..height {
            for x in 0..width {
                let mut sums = [0_u64; 4];
                let mut count = 0;
                for line in covered(y, height, self.height) {
                    for column in covered(x, width, self.width) {
                        let at = (line * self.width + column) as usize * Self::BYTES_PER_PIXEL;
                        for (sum, value) in sums.iter_mut().zip(&self.pixels[at..]) {
                            *sum += u64::from(*value);
                        }
                        count += 1;
                    }
                }
                pixels.extend(sums.map(|sum| ((sum + count / 2) / count) as u8));
            }
        }
        Picture {
            width,
            height,
            pixels,
        }
    }

    /// The picture as the bytes of a PNG.
    pub fn to_png(&self) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        self.write_png(&mut bytes)?;
        Ok(bytes)
    }

    fn write_png(&self, to: impl Write) -> io::Result<()> {
        let mut encoder = png::Encoder::new(BufWriter::new(to), self.width, self.height);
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

    /// Saves as `<stem>.png` in `folder`; see [`new_file`]. An existing file is
    /// never overwritten.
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
    fn scaling_keeps_corners_and_blends_between_pixels() {
        let big = grid(2, 2).scaled(3);
        assert_eq!((big.width, big.height), (6, 6));
        assert_eq!(corner(&big), (0, 0));
        assert_eq!(&big.pixels[big.pixels.len() - 4..], &[1, 1, 0, 255]);
        assert_eq!(big.pixels.len(), 6 * 6 * 4);
        assert!(grid(3, 3).scaled(1) == grid(3, 3));
    }

    #[test]
    fn padding_adds_background_around_tiny_pictures() {
        let padded = grid(3, 2).padded_to(5);
        assert_eq!((padded.width, padded.height), (5, 5));
        // The original stays at the top left.
        assert!(padded.crop(0, 0, 3, 2).unwrap() == grid(3, 2));
        let added = padded.crop(4, 4, 1, 1).unwrap();
        assert_eq!(added.pixels, vec![0, 0, 0, 255]);
        assert!(grid(60, 60).padded_to(48) == grid(60, 60));
    }

    #[test]
    fn shrinking_keeps_the_shape_and_averages() {
        // Black and white columns average to grey.
        let striped = Picture {
            width: 400,
            height: 100,
            pixels: (0..400 * 100)
                .flat_map(|i| {
                    let value = if i % 2 == 0 { 0 } else { 255 };
                    [value, value, value, 255]
                })
                .collect(),
        };
        let small = striped.shrunk_to(200, 200);
        assert_eq!((small.width, small.height), (200, 50));
        assert_eq!(small.pixels.len(), 200 * 50 * 4);
        assert_eq!(&small.pixels[..4], &[128, 128, 128, 255]);
        // Never enlarged, and never narrower than a pixel.
        assert!(grid(10, 8).shrunk_to(240, 64) == grid(10, 8));
        let thin = grid(2, 200).shrunk_to(240, 64);
        assert_eq!((thin.width, thin.height), (1, 64));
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
