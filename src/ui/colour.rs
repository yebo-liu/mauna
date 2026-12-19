//! Pictures in the colours they were made in. A file may say what its numbers
//! mean (an ICC profile): a screenshot those of its screen, a figure for print
//! its inks. Terminals take numbers as sRGB, so they are converted to it.

use std::path::Path;

use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbImage, RgbaImage};
use moxcms::{ColorProfile, DataColorSpace, Layout, TransformOptions};
use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
use zune_jpeg::JpegDecoder;

/// The picture at `path` in sRGB, or None when it cannot be read.
pub(super) fn read(path: &Path) -> Option<DynamicImage> {
    let file = ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    if file.format() == Some(ImageFormat::Jpeg) {
        if let Some(image) = std::fs::read(path).ok().and_then(|b| from_inks(&b)) {
            return Some(image);
        }
    }
    let mut decoder = file.into_decoder().ok()?;
    let profile = decoder.icc_profile().ok().flatten();
    let image = DynamicImage::from_decoder(decoder).ok()?;
    let converted = profile.and_then(|p| to_srgb(&image, &p));
    Some(converted.unwrap_or(image))
}

/// `image` in sRGB, its numbers being those of `profile`.
fn to_srgb(image: &DynamicImage, profile: &[u8]) -> Option<DynamicImage> {
    let profile = ColorProfile::new_from_slice(profile).ok()?;
    let (from, layout) = match profile.color_space {
        DataColorSpace::Rgb if !is_grey(image) => (image.to_rgba8().into_raw(), Layout::Rgba),
        DataColorSpace::Gray if is_grey(image) => {
            (image.to_luma_alpha8().into_raw(), Layout::GrayAlpha)
        }
        // A profile for another kind of picture says nothing about this one.
        _ => return None,
    };
    let mut to = RgbaImage::new(image.width(), image.height());
    convert(&profile, &from, layout, &mut to, Layout::Rgba)?;
    Some(DynamicImage::ImageRgba8(to))
}

fn is_grey(image: &DynamicImage) -> bool {
    !image.color().has_color()
}

/// A JPEG made for print: cyan, magenta, yellow and black, with the profile of
/// its inks. None for any other, and for one without a profile.
fn from_inks(jpeg: &[u8]) -> Option<DynamicImage> {
    let mut decoder = JpegDecoder::new(ZCursor::new(jpeg));
    decoder.decode_headers().ok()?;
    let stored = decoder.input_colorspace()?;
    if !matches!(stored, ColorSpace::CMYK | ColorSpace::YCCK) {
        return None;
    }
    let profile = ColorProfile::new_from_slice(&decoder.icc_profile()?).ok()?;
    if profile.color_space != DataColorSpace::Cmyk {
        return None;
    }
    let (width, height) = decoder.dimensions()?;
    // As stored: the decoder's own way to RGB knows nothing of inks.
    decoder.set_options(DecoderOptions::default().jpeg_set_out_colorspace(stored));
    let mut inks = decoder.decode().ok()?;
    for pixel in inks.as_chunks_mut::<4>().0 {
        *pixel = amounts(*pixel, stored == ColorSpace::YCCK);
    }
    let mut to = RgbImage::new(width.try_into().ok()?, height.try_into().ok()?);
    // Four inks are laid out as four colours are.
    convert(&profile, &inks, Layout::Rgba, &mut to, Layout::Rgb)?;
    Some(DynamicImage::ImageRgb8(to))
}

/// How much of each ink a pixel takes, 255 for all of it. Photoshop, whose way
/// the others follow, stores the paper left white instead; and in YCCK the
/// first three as brightness and two colour differences.
fn amounts(stored: [u8; 4], ycck: bool) -> [u8; 4] {
    let [a, b, c, black] = stored;
    let white = if ycck {
        let (y, cb, cr) = (f32::from(a), f32::from(b) - 128.0, f32::from(c) - 128.0);
        [
            y + 1.402 * cr,
            y - 0.344_136 * cb - 0.714_136 * cr,
            y + 1.772 * cb,
        ]
        .map(|v| v.round() as u8)
    } else {
        [a, b, c]
    };
    [255 - white[0], 255 - white[1], 255 - white[2], 255 - black]
}

fn convert(
    profile: &ColorProfile,
    from: &[u8],
    layout: Layout,
    to: &mut [u8],
    to_layout: Layout,
) -> Option<()> {
    let options = TransformOptions::default();
    profile
        .create_transform_8bit(layout, &ColorProfile::new_srgb(), to_layout, options)
        .ok()?
        .transform(from, to)
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{codecs::png::PngEncoder, GenericImageView, ImageEncoder, Rgba};

    /// Read a PNG of one pixel with `profile`.
    fn one_pixel(name: &str, pixel: [u8; 4], profile: Option<Vec<u8>>) -> Rgba<u8> {
        let path = std::env::temp_dir().join(format!("wodu-{name}-{}.png", std::process::id()));
        let mut png = PngEncoder::new(std::fs::File::create(&path).unwrap());
        if let Some(profile) = profile {
            png.set_icc_profile(profile).unwrap();
        }
        png.write_image(&pixel, 1, 1, image::ExtendedColorType::Rgba8)
            .unwrap();
        let read = read(&path).unwrap().get_pixel(0, 0);
        std::fs::remove_file(path).unwrap();
        read
    }

    #[test]
    fn colours_of_another_screen_are_converted() {
        let p3 = ColorProfile::new_display_p3().encode().unwrap();
        let Rgba([r, g, b, a]) = one_pixel("p3", [164, 251, 166, 128], Some(p3));
        // Greener than the numbers say: Display P3 reaches further than sRGB.
        assert!(r < 145 && g >= 250 && b < 162, "{r} {g} {b}");
        assert_eq!(a, 128);
    }

    #[test]
    fn colours_without_a_profile_stay() {
        let pixel = [164, 251, 166, 128];
        assert_eq!(one_pixel("plain", pixel, None).0, pixel);
    }

    #[test]
    fn a_profile_that_makes_no_sense_is_left_aside() {
        let pixel = [164, 251, 166, 255];
        assert_eq!(one_pixel("bad", pixel, Some(vec![1; 200])).0, pixel);
    }

    #[test]
    fn inks_are_what_is_not_left_white() {
        assert_eq!(amounts([255, 255, 255, 255], false), [0, 0, 0, 0]);
        assert_eq!(amounts([255, 0, 10, 255], false), [0, 255, 245, 0]);
        // Red as brightness and differences: no cyan, all magenta and yellow.
        assert_eq!(amounts([76, 85, 255, 255], true), [1, 255, 255, 0]);
    }
}
