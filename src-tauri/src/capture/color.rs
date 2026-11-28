//! A colour picked from the frozen frame, and how it is written.

use serde::Deserialize;

use super::picture::Picture;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

/// Which way of writing it goes on the clipboard.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Hex,
    Rgb,
}

impl Color {
    /// The pixel at (`x`, `y`), or `None` outside the picture.
    pub fn at(picture: &Picture, x: i32, y: i32) -> Option<Color> {
        let pixel = picture.crop(x, y, 1, 1)?;
        // A negative position would be trimmed onto the edge by the crop.
        if x < 0 || y < 0 {
            return None;
        }
        Some(Color {
            red: pixel.pixels[0],
            green: pixel.pixels[1],
            blue: pixel.pixels[2],
        })
    }

    pub fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.red, self.green, self.blue)
    }

    pub fn rgb(self) -> String {
        format!("rgb({}, {}, {})", self.red, self.green, self.blue)
    }

    pub fn write(self, format: Format) -> String {
        match format {
            Format::Hex => self.hex(),
            Format::Rgb => self.rgb(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_hex_and_rgb() {
        let color = Color {
            red: 255,
            green: 8,
            blue: 160,
        };
        assert_eq!(color.write(Format::Hex), "#FF08A0");
        assert_eq!(color.write(Format::Rgb), "rgb(255, 8, 160)");
    }

    #[test]
    fn reads_the_exact_pixel_and_nothing_outside() {
        let picture = Picture {
            width: 2,
            height: 2,
            pixels: vec![1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, 10, 11, 12, 255],
        };
        assert_eq!(
            Color::at(&picture, 1, 1),
            Some(Color {
                red: 10,
                green: 11,
                blue: 12
            })
        );
        for (x, y) in [(2, 0), (0, 2), (-1, 0), (0, -1)] {
            assert_eq!(Color::at(&picture, x, y), None, "({x}, {y})");
        }
    }
}
