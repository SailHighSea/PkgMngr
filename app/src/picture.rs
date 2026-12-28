//! Icons and logos as pixels Slint can draw.

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

/// Makers' logos are small; anything much larger is not one.
const MOST: u32 = 2048;

/// PNG, ICO, GIF, WebP or JPEG bytes. `None` for anything else or anything broken.
pub fn decode(bytes: &[u8]) -> Option<Image> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MOST);
    limits.max_image_height = Some(MOST);
    reader.limits(limits);
    let pixels = reader.decode().ok()?.into_rgba8();
    Some(Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(pixels.as_raw(), pixels.width(), pixels.height())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageFormat;

    fn sample(format: ImageFormat) -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        let drawn = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(16, 16, image::Rgba([200, 60, 20, 255])));
        // JPEG has no transparency.
        let drawn = if format == ImageFormat::Jpeg { drawn.into_rgb8().into() } else { drawn };
        drawn.write_to(&mut bytes, format).unwrap();
        bytes.into_inner()
    }

    #[test]
    fn the_logo_formats_are_read_and_rubbish_is_not() {
        for format in [ImageFormat::Png, ImageFormat::Ico, ImageFormat::Gif, ImageFormat::WebP, ImageFormat::Jpeg] {
            assert_eq!(decode(&sample(format)).map(|i| i.size().width), Some(16), "{format:?}");
        }
        assert!(decode(b"<svg/>").is_none());
        assert!(decode(&sample(ImageFormat::Png)[..20]).is_none());
        assert!(decode(&[]).is_none());
    }
}
