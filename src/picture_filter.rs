//! A theme's look for background pictures, applied once when a picture loads: big pixels,
//! the 16 colours of an eighties home computer, or neon scanlines.
use crate::model::{PictureEffect, PictureFilter, PictureLook, PictureTone, Vignette};
use image::RgbaImage;

/// The 16-colour palette of the C64 theme.
const C64_PALETTE: [[u8; 3]; 16] = [
    [0x00, 0x00, 0x00],
    [0xff, 0xff, 0xff],
    [0x88, 0x39, 0x32],
    [0x67, 0xb6, 0xbd],
    [0x8b, 0x3f, 0x96],
    [0x55, 0xa0, 0x49],
    [0x40, 0x31, 0x8d],
    [0xbf, 0xce, 0x72],
    [0x8b, 0x54, 0x29],
    [0x57, 0x42, 0x00],
    [0xb8, 0x69, 0x62],
    [0x50, 0x50, 0x50],
    [0x78, 0x78, 0x78],
    [0x94, 0xe0, 0x89],
    [0x78, 0x69, 0xc4],
    [0x9f, 0x9f, 0x9f],
];

/// 4×4 ordered dither, in steps of 1/16.
const BAYER: [[f32; 4]; 4] = [
    [0., 8., 2., 10.],
    [12., 4., 14., 6.],
    [3., 11., 1., 9.],
    [15., 7., 13., 5.],
];

/// Applies a whole look in place: the theme's filter, the tone, the effect, then the vignette.
pub fn apply_look(look: PictureLook, image: &mut RgbaImage) {
    apply(look.theme, image);
    tone(look.tone, image);
    effect(look.effect, image);
    vignette(look.vignette, image);
}

fn luma(p: &image::Rgba<u8>) -> f32 {
    0.299 * f32::from(p[0]) + 0.587 * f32::from(p[1]) + 0.114 * f32::from(p[2])
}

/// Black and white and sepia, a cooler or warmer cast, or a photo-filter look.
fn tone(tone: PictureTone, image: &mut RgbaImage) {
    if tone == PictureTone::Natural {
        return;
    }
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    for p in image.pixels_mut() {
        let y = luma(p);
        let rgb = [f32::from(p[0]), f32::from(p[1]), f32::from(p[2])];
        let out: [f32; 3] = match tone {
            PictureTone::Natural => rgb,
            PictureTone::Mono => [y, y, y],
            PictureTone::Sepia => [y * 1.07, y * 0.87, y * 0.64],
            PictureTone::Cool => [rgb[0] * 0.82, rgb[1] * 0.95, rgb[2] * 1.12],
            PictureTone::Warm => [rgb[0] * 1.1, rgb[1] * 1.0, rgb[2] * 0.84],
            // Lifted blacks, softer colours and a little warmth: an old print.
            PictureTone::Faded => {
                let soft = rgb.map(|v| mix(v, y, 0.35));
                [soft[0] * 0.78 + 46., soft[1] * 0.76 + 42., soft[2] * 0.72 + 38.]
            }
            // Stronger colours and a little more contrast.
            PictureTone::Vivid => rgb.map(|v| (mix(y, v, 1.4) - 128.) * 1.08 + 128.),
            // Late sun: warm light, gold in the highlights.
            PictureTone::Golden => {
                let t = (y / 255.).powf(0.8);
                [rgb[0] * mix(1.05, 1.18, t), rgb[1] * mix(0.98, 1.06, t), rgb[2] * mix(0.86, 0.74, t)]
            }
            // Teal in the shadows, orange in the light, as in films.
            PictureTone::TealOrange => {
                let t = y / 255.;
                [
                    rgb[0] * mix(0.8, 1.14, t),
                    rgb[1] * mix(1.02, 1.0, t),
                    rgb[2] * mix(1.14, 0.8, t),
                ]
            }
        };
        for i in 0..3 {
            p[i] = out[i].clamp(0., 255.) as u8;
        }
    }
}

/// Film grain, TV scanlines, or a soft glow round the bright parts.
fn effect(effect: PictureEffect, image: &mut RgbaImage) {
    let (width, height) = image.dimensions();
    // Sized for the screen, so 1080p and 4K pictures look alike.
    let unit = (height / 1080).max(1);
    match effect {
        PictureEffect::None => {}
        PictureEffect::Grain => {
            for (x, y, p) in image.enumerate_pixels_mut() {
                let (x, y) = (x / unit, y / unit);
                // A fixed hash per spot: the same grain every time the picture loads.
                let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263);
                h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
                let noise = ((h >> 24) as f32 / 255. - 0.5) * 26.;
                for i in 0..3 {
                    p[i] = (f32::from(p[i]) + noise).clamp(0., 255.) as u8;
                }
            }
        }
        PictureEffect::Scanlines => {
            for (_, y, p) in image.enumerate_pixels_mut() {
                if (y / unit) % 3 == 2 {
                    for i in 0..3 {
                        p[i] = (f32::from(p[i]) * 0.72) as u8;
                    }
                }
            }
        }
        PictureEffect::Glow => {
            // The bright parts, small and blurred, laid back over the picture.
            let step = 16;
            let (sw, sh) = (width.div_ceil(step), height.div_ceil(step));
            let mut bright = vec![[0f32; 3]; (sw * sh) as usize];
            for sy in 0..sh {
                for sx in 0..sw {
                    let p = image.get_pixel((sx * step).min(width - 1), (sy * step).min(height - 1));
                    let over = ((luma(p) - 150.) / 105.).clamp(0., 1.);
                    bright[(sy * sw + sx) as usize] = [0, 1, 2].map(|i| f32::from(p[i]) * over);
                }
            }
            for _ in 0..3 {
                let copy = bright.clone();
                for sy in 0..sh {
                    for sx in 0..sw {
                        let mut sum = [0f32; 3];
                        let mut n = 0.;
                        for (dx, dy) in [(0i32, 0i32), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                            let (x, y) = (sx as i32 + dx, sy as i32 + dy);
                            if x >= 0 && y >= 0 && x < sw as i32 && y < sh as i32 {
                                let c = copy[(y as u32 * sw + x as u32) as usize];
                                for i in 0..3 {
                                    sum[i] += c[i];
                                }
                                n += 1.;
                            }
                        }
                        bright[(sy * sw + sx) as usize] = sum.map(|v| v / n);
                    }
                }
            }
            for (x, y, p) in image.enumerate_pixels_mut() {
                let g = bright[((y / step).min(sh - 1) * sw + (x / step).min(sw - 1)) as usize];
                for i in 0..3 {
                    let v = f32::from(p[i]);
                    // Screen blend: brightens without clipping.
                    p[i] = (255. - (255. - v) * (255. - g[i] * 0.7) / 255.) as u8;
                }
            }
        }
    }
}

/// Corners fall off towards black, as through an old lens; stronger levels reach further in.
fn vignette(level: Vignette, image: &mut RgbaImage) {
    let (depth, start) = match level {
        Vignette::Off => return,
        Vignette::Low => (0.5, 0.5),
        Vignette::Medium => (0.72, 0.38),
        Vignette::Strong => (0.9, 0.25),
    };
    let (width, height) = image.dimensions();
    let (cx, cy) = (width as f32 / 2., height as f32 / 2.);
    for (x, y, p) in image.enumerate_pixels_mut() {
        let dx = (x as f32 - cx) / cx;
        let dy = (y as f32 - cy) / cy;
        let d = (dx * dx * 0.9 + dy * dy * 1.1).sqrt();
        let shade = 1. - depth * ((d - start) / (1.4 - start)).clamp(0., 1.).powf(1.5);
        for i in 0..3 {
            p[i] = (f32::from(p[i]) * shade) as u8;
        }
    }
}

/// Applies `filter` to a decoded picture in place.
pub fn apply(filter: PictureFilter, image: &mut RgbaImage) {
    match filter {
        PictureFilter::None => {}
        // Small blocks: the picture stays recognisable.
        PictureFilter::Pixel => pixelate(image, block(image, 320), block(image, 320), Some(8)),
        PictureFilter::C64 => c64(image),
        PictureFilter::Neon => neon(image),
    }
}

/// A block size that gives about `across` blocks over the picture's width.
fn block(image: &RgbaImage, across: u32) -> u32 {
    (image.width() / across).max(1)
}

/// Averages each `bw`×`bh` block into one colour; `levels` posterizes each channel.
fn pixelate(image: &mut RgbaImage, bw: u32, bh: u32, levels: Option<u32>) {
    let (width, height) = image.dimensions();
    for by in (0..height).step_by(bh as usize) {
        for bx in (0..width).step_by(bw as usize) {
            let (x1, y1) = ((bx + bw).min(width), (by + bh).min(height));
            let mut sum = [0u32; 4];
            let mut count = 0;
            for y in by..y1 {
                for x in bx..x1 {
                    let p = image.get_pixel(x, y).0;
                    for i in 0..4 {
                        sum[i] += u32::from(p[i]);
                    }
                    count += 1;
                }
            }
            let mut colour = sum.map(|v| (v / count.max(1)) as u8);
            if let Some(levels) = levels {
                let step = 255 / (levels - 1);
                for channel in &mut colour[..3] {
                    *channel = ((u32::from(*channel) + step / 2) / step * step).min(255) as u8;
                }
            }
            for y in by..y1 {
                for x in bx..x1 {
                    image.put_pixel(x, y, image::Rgba(colour));
                }
            }
        }
    }
}

/// Wide pixels in the 16 colours, with ordered dithering between the nearest two.
fn c64(image: &mut RgbaImage) {
    // 160 wide pixels across, as in the computer's multicolour mode.
    let bw = block(image, 160);
    let bh = (bw / 2).max(1);
    pixelate(image, bw, bh, None);
    let (width, height) = image.dimensions();
    for by in (0..height).step_by(bh as usize) {
        for bx in (0..width).step_by(bw as usize) {
            let p = image.get_pixel(bx, by).0;
            let rgb = [f32::from(p[0]), f32::from(p[1]), f32::from(p[2])];
            let (first, second, share) = nearest_two(rgb);
            let threshold = BAYER[((by / bh) % 4) as usize][((bx / bw) % 4) as usize] / 16.;
            let pick = if share > threshold { second } else { first };
            let colour = C64_PALETTE[pick];
            for y in by..(by + bh).min(height) {
                for x in bx..(bx + bw).min(width) {
                    image.put_pixel(x, y, image::Rgba([colour[0], colour[1], colour[2], p[3]]));
                }
            }
        }
    }
}

/// The two nearest palette colours, and how far towards the second the colour lies (0..0.5).
fn nearest_two(rgb: [f32; 3]) -> (usize, usize, f32) {
    let distance = |c: [u8; 3]| -> f32 {
        (0..3)
            .map(|i| (rgb[i] - f32::from(c[i])).powi(2))
            .sum::<f32>()
            .sqrt()
    };
    let mut order: Vec<(usize, f32)> = C64_PALETTE
        .iter()
        .enumerate()
        .map(|(i, c)| (i, distance(*c)))
        .collect();
    order.sort_by(|a, b| a.1.total_cmp(&b.1));
    let (a, da) = order[0];
    let (b, db) = order[1];
    let share = if da + db > 0. { da / (da + db) } else { 0. };
    (a, b, share)
}

/// Neon: colours pushed towards magenta and cyan, dark scanlines, and a slight colour split.
fn neon(image: &mut RgbaImage) {
    let source = image.clone();
    let (width, height) = image.dimensions();
    let shift = (width / 640).max(1);
    let line = (height / 270).max(2);
    for y in 0..height {
        let dim = if (y / (line / 2).max(1)) % 2 == 1 { 0.72 } else { 1. };
        for x in 0..width {
            let red = source.get_pixel(x.saturating_sub(shift), y).0[0];
            let p = source.get_pixel(x, y).0;
            let blue = source.get_pixel((x + shift).min(width - 1), y).0[2];
            let luma = (0.3 * f32::from(red) + 0.59 * f32::from(p[1]) + 0.11 * f32::from(blue)) / 255.;
            // Shadows lean magenta, highlights cyan.
            let tint = [255. * (0.55 + 0.45 * (1. - luma)), 255. * (0.35 + 0.65 * luma), 255.];
            let mix = |value: u8, tint: f32| -> u8 {
                ((f32::from(value) * 0.7 + tint * luma * 0.3) * dim).clamp(0., 255.) as u8
            };
            image.put_pixel(
                x,
                y,
                image::Rgba([mix(red, tint[0]), mix(p[1], tint[1]), mix(blue, tint[2]), p[3]]),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stronger_vignettes_darken_more_and_every_tone_and_effect_changes_the_picture() {
        let corner = |level| {
            let mut image = gradient();
            apply_look(PictureLook { vignette: level, ..Default::default() }, &mut image);
            image.get_pixel(0, 0)[2]
        };
        assert!(corner(Vignette::Low) > corner(Vignette::Medium));
        assert!(corner(Vignette::Medium) > corner(Vignette::Strong));
        for tone in PictureTone::ALL.into_iter().skip(1) {
            let mut image = gradient();
            apply_look(PictureLook { tone, ..Default::default() }, &mut image);
            assert_ne!(image, gradient(), "{tone:?}");
        }
        for effect in PictureEffect::ALL.into_iter().skip(1) {
            let mut image = gradient();
            apply_look(PictureLook { effect, ..Default::default() }, &mut image);
            assert_ne!(image, gradient(), "{effect:?}");
        }
    }

    fn gradient() -> RgbaImage {
        RgbaImage::from_fn(320, 180, |x, y| image::Rgba([(x % 256) as u8, (y * 2 % 256) as u8, 128, 255]))
    }

    #[test]
    fn pixel_filter_makes_flat_blocks_and_c64_uses_only_its_palette() {
        let mut pixel = gradient();
        apply(PictureFilter::Pixel, &mut pixel);
        let size = block(&pixel, 320);
        assert_eq!(pixel.get_pixel(0, 0), pixel.get_pixel(size - 1, size - 1));

        let mut c64 = gradient();
        apply(PictureFilter::C64, &mut c64);
        for p in c64.pixels() {
            assert!(C64_PALETTE.contains(&[p[0], p[1], p[2]]), "{p:?}");
        }

        let mut neon = gradient();
        apply(PictureFilter::Neon, &mut neon);
        assert_ne!(neon, gradient());
        assert_eq!(neon.dimensions(), (320, 180));

        let mut mono = gradient();
        apply_look(PictureLook { tone: PictureTone::Mono, vignette: crate::model::Vignette::Medium, ..Default::default() }, &mut mono);
        let p = mono.get_pixel(160, 90);
        assert!(p[0] == p[1] && p[1] == p[2]);
        // The vignette darkens a corner more than the middle.
        let corner = mono.get_pixel(0, 0)[0];
        let mut plain = gradient();
        apply_look(PictureLook { tone: PictureTone::Mono, ..Default::default() }, &mut plain);
        assert!(corner < plain.get_pixel(0, 0)[0] || plain.get_pixel(0, 0)[0] == 0);
    }
}
