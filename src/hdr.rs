//! HDR pictures (e.g. HDR game screenshots saved as 16-bit PNG with PQ / BT.2020) look grey
//! and flat when their values are shown as ordinary sRGB. Such pictures are tone mapped to
//! SDR (BT.709, sRGB) once, when they are prepared as a background.

use std::sync::OnceLock;

/// cICP colour primaries BT.2020 and transfer function SMPTE ST 2084 (PQ).
const PRIMARIES_BT2020: u8 = 9;
const TRANSFER_PQ: u8 = 16;
/// Nits shown as SDR white (BT.2408 reference white).
const REFERENCE_WHITE: f32 = 203.;
/// Above this (as a share of SDR white) highlights roll off softly instead of clipping.
const KNEE: f32 = 0.75;

/// The PNG's cICP chunk as (primaries, transfer), if it has one before the image data.
pub fn png_cicp(bytes: &[u8]) -> Option<(u8, u8)> {
    const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    if !bytes.starts_with(SIGNATURE) {
        return None;
    }
    let mut at = SIGNATURE.len();
    while at + 8 <= bytes.len() {
        let length = u32::from_be_bytes(bytes[at..at + 4].try_into().ok()?) as usize;
        let kind = &bytes[at + 4..at + 8];
        let data = bytes.get(at + 8..at + 8 + length)?;
        match kind {
            b"cICP" if length >= 2 => return Some((data[0], data[1])),
            b"IDAT" | b"IEND" => return None,
            _ => {}
        }
        at += 12 + length;
    }
    None
}

pub fn is_pq_bt2020(bytes: &[u8]) -> bool {
    png_cicp(bytes) == Some((PRIMARIES_BT2020, TRANSFER_PQ))
}

/// The picture tone mapped to SDR when the file marks it as PQ / BT.2020, otherwise unchanged.
pub fn tone_map_if_hdr(bytes: &[u8], image: image::DynamicImage) -> image::DynamicImage {
    if is_pq_bt2020(bytes) {
        tone_map(&image)
    } else {
        image
    }
}

/// PQ code value (0..=65535) to linear light, where 1.0 is SDR white.
fn pq_table() -> &'static [f32] {
    static TABLE: OnceLock<Vec<f32>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let (m1, m2) = (2610. / 16384., 2523. / 4096. * 128.);
        let (c1, c2, c3) = (3424. / 4096., 2413. / 4096. * 32., 2392. / 4096. * 32.);
        (0..=u16::MAX)
            .map(|code| {
                let e = (f64::from(code) / 65535.).powf(1. / m2);
                let nits = ((e - c1).max(0.) / (c2 - c3 * e)).powf(1. / m1) * 10000.;
                (nits / f64::from(REFERENCE_WHITE)) as f32
            })
            .collect()
    })
}

/// Linear 0..=1 (4096 steps) to 8-bit sRGB.
fn srgb_table() -> &'static [u8] {
    static TABLE: OnceLock<Vec<u8>> = OnceLock::new();
    TABLE.get_or_init(|| {
        (0..4096)
            .map(|step| {
                let v = step as f32 / 4095.;
                let s = if v <= 0.003_130_8 {
                    v * 12.92
                } else {
                    1.055 * v.powf(1. / 2.4) - 0.055
                };
                (s * 255.).round().clamp(0., 255.) as u8
            })
            .collect()
    })
}

/// Soft highlight roll-off: unchanged below the knee, approaching 1.0 above it.
fn roll_off(x: f32) -> f32 {
    if x <= KNEE {
        x
    } else {
        let t = (x - KNEE) / (1. - KNEE);
        KNEE + (1. - KNEE) * t / (1. + t)
    }
}

fn map_pixel(pq: &[f32], srgb: &[u8], r: u16, g: u16, b: u16) -> [u8; 3] {
    let (r, g, b) = (pq[r as usize], pq[g as usize], pq[b as usize]);
    // BT.2020 to BT.709 primaries (linear light).
    let rgb = [
        1.660_491 * r - 0.587_641 * g - 0.072_850 * b,
        -0.124_550 * r + 1.132_9 * g - 0.008_349 * b,
        -0.018_151 * r - 0.100_579 * g + 1.118_73 * b,
    ]
    .map(|v| v.max(0.));
    // Roll off on the brightest channel so bright colours keep their hue.
    let peak = rgb[0].max(rgb[1]).max(rgb[2]);
    let scale = if peak > KNEE {
        roll_off(peak) / peak
    } else {
        1.
    };
    rgb.map(|v| srgb[((v * scale).clamp(0., 1.) * 4095.).round() as usize])
}

/// PQ / BT.2020 picture to SDR sRGB, keeping alpha.
pub fn tone_map(image: &image::DynamicImage) -> image::DynamicImage {
    let pq = pq_table();
    let srgb = srgb_table();
    let rgba = image.to_rgba16();
    let alpha = image.color().has_alpha();
    if alpha {
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_fn(
            rgba.width(),
            rgba.height(),
            |x, y| {
                let [r, g, b, a] = rgba.get_pixel(x, y).0;
                let [r, g, b] = map_pixel(pq, srgb, r, g, b);
                image::Rgba([r, g, b, (a >> 8) as u8])
            },
        ))
    } else {
        image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(
            rgba.width(),
            rgba.height(),
            |x, y| {
                let [r, g, b, _] = rgba.get_pixel(x, y).0;
                image::Rgb(map_pixel(pq, srgb, r, g, b))
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = !0u32;
        for &byte in bytes {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xedb8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    /// A 16-bit PNG with a cICP chunk right after IHDR.
    fn png(pixels: &[[u16; 3]], cicp: Option<[u8; 4]>) -> Vec<u8> {
        let image =
            image::ImageBuffer::<image::Rgb<u16>, _>::from_fn(pixels.len() as u32, 1, |x, _| {
                image::Rgb(pixels[x as usize])
            });
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgb16(image)
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        if let Some(data) = cicp {
            let mut chunk = Vec::new();
            chunk.extend_from_slice(&4u32.to_be_bytes());
            chunk.extend_from_slice(b"cICP");
            chunk.extend_from_slice(&data);
            chunk.extend_from_slice(&crc32(&chunk[4..]).to_be_bytes());
            // Signature (8) + IHDR chunk (25).
            bytes.splice(33..33, chunk);
        }
        bytes
    }

    #[test]
    fn hdr_pq_png_is_tone_mapped_with_real_blacks() {
        // PQ code for about 0 nits, about 203 nits (SDR white) and 10000 nits.
        let pq_white = (0.580_7 * 65535.) as u16;
        let bytes = png(
            &[[0, 0, 0], [pq_white; 3], [65535; 3], [0, 30000, 0]],
            Some([9, 16, 0, 1]),
        );
        assert_eq!(png_cicp(&bytes), Some((9, 16)));
        let decoded = image::load_from_memory(&bytes).unwrap();
        let mapped = tone_map_if_hdr(&bytes, decoded).to_rgb8();
        let p = |x| mapped.get_pixel(x, 0).0;
        assert_eq!(p(0), [0, 0, 0], "black stays black");
        assert!(p(1).iter().all(|&v| (215..=245).contains(&v)), "{:?}", p(1));
        assert!(p(2).iter().all(|&v| v >= 250), "{:?}", p(2));
        let green = p(3);
        assert!(
            green[1] > green[0] + 60 && green[1] > green[2] + 60,
            "{green:?}"
        );
    }

    #[test]
    fn sdr_png_is_unchanged() {
        let bytes = png(&[[1000, 30000, 65535]], None);
        assert_eq!(png_cicp(&bytes), None);
        let decoded = image::load_from_memory(&bytes).unwrap();
        let same = tone_map_if_hdr(&bytes, decoded.clone());
        assert_eq!(same, decoded);
    }

    /// Converts a real HDR screenshot for a visual check:
    /// LUMA_HDR_SAMPLE=in.png LUMA_HDR_OUT=out.jpg cargo test hdr_sample -- --ignored
    #[test]
    #[ignore]
    fn hdr_sample() {
        let input = std::env::var("LUMA_HDR_SAMPLE").unwrap();
        let output = std::env::var("LUMA_HDR_OUT").unwrap();
        let bytes = std::fs::read(input).unwrap();
        println!("cICP: {:?}", png_cicp(&bytes));
        let decoded = image::load_from_memory(&bytes).unwrap();
        let mapped = crate::wallpapers::cover(&tone_map_if_hdr(&bytes, decoded));
        mapped.save(output).unwrap();
    }
}
