//! Applied once, before a paint reaches either the CPU canvas or a recorded GPU scene.
use crate::PageTheme;
use crate::render::{oklab_gamut, rgb8_to_oklab};
use hayro_interpret::{ImageData, LumaData, RgbData};
use std::sync::LazyLock;
use vello_cpu::color::{AlphaColor, Oklab, Srgb};

impl PageTheme {
    /// Map a straight-alpha sRGB paint, including text drawn by the viewer over an edited page.
    pub fn ink(self, rgba: [u8; 4], text: bool) -> [u8; 4] {
        if self.drawn() != self {
            return self.on_light_paper(rgba);
        }
        self.paint(rgba, text, false)
    }

    pub fn paint(self, rgba: [u8; 4], text: bool, highlight: bool) -> [u8; 4] {
        if self == Self::Original {
            return rgba;
        }
        let [r, g, b, a] = rgba;
        if r == g && g == b {
            return self.neutral(r, a);
        }
        self.night(AlphaColor::from_rgba8(r, g, b, a), text, highlight).to_rgba8().to_u8_array()
    }

    /// A mesh commonly repeats the same 8-bit colour across hundreds of adjacent pixels.
    /// Cache the unassociated colour, not the alpha, and keep the day path allocation-free.
    pub fn texture_mapper(self) -> impl FnMut([f32; 4]) -> AlphaColor<Srgb> {
        let mut cache = self.is_dark().then(|| vec![None; 256]);
        move |sample| {
            let color = AlphaColor::<Srgb>::new(sample);
            let Some(table) = &mut cache else { return color };
            let [r, g, b, _] = color.to_rgba8().to_u8_array();
            let index = r.wrapping_mul(17).wrapping_add(g.wrapping_mul(5)).wrapping_add(b);
            let slot = &mut table[index as usize];
            if let Some((key, mapped)) = *slot && key == [r, g, b] {
                return AlphaColor::<Srgb>::new(mapped).with_alpha(sample[3]);
            }
            let [r1, g1, b1, _] = self.ink([r, g, b, 255], false);
            let mapped = AlphaColor::<Srgb>::from_rgba8(r1, g1, b1, 255);
            *slot = Some(([r, g, b], mapped.components));
            mapped.with_alpha(sample[3])
        }
    }

    pub fn shade(self, rgba: [f32; 4]) -> AlphaColor<Srgb> {
        let color = AlphaColor::new(rgba);
        if self == Self::Original { color } else { self.night(color, false, false) }
    }

    /// Adapt a straight-alpha RGBA8 image with the same rules decoded PDF images use. Returns
    /// [`adapt`]'s result, which is always `false` here because the input is RGB (only an
    /// in-place mapped single-channel image reports `true`).
    pub fn adapt_rgba_image(self, rgba: &mut [u8], width: u32, height: u32, paper_sized: bool, glyph: bool) -> bool {
        // Light paper is the finished page moved to its colours, pictures with it (`finish`).
        if !self.is_dark() || width == 0 || height == 0 {
            return false;
        }
        let Some(pixels) = (width as usize).checked_mul(height as usize) else { return false };
        let Some(rgba_len) = pixels.checked_mul(4) else { return false };
        if rgba.len() < rgba_len {
            return false;
        }
        let mut rgb = Vec::with_capacity(pixels.saturating_mul(3));
        let mut transparent = false;
        for px in rgba[..rgba_len].chunks_exact(4) {
            rgb.extend_from_slice(&px[..3]);
            transparent |= px[3] != 255;
        }
        let mut image = ImageData::Rgb(RgbData { data: rgb, width, height, interpolate: false, scale_factors: (1.0, 1.0) });
        let alpha = transparent.then(|| {
            let mut mask = Vec::with_capacity(pixels);
            for px in rgba[..rgba_len].chunks_exact(4) {
                mask.push(px[3]);
            }
            LumaData { data: mask, width, height, interpolate: false, scale_factors: (1.0, 1.0) }
        });
        let adapted = adapt(self, &mut image, alpha.as_ref(), paper_sized, glyph);
        match image {
            ImageData::Rgb(rgb) if rgb.data.len() == pixels * 3 && rgb.width == width && rgb.height == height => {
                for (px, sample) in rgba[..rgba_len].chunks_exact_mut(4).zip(rgb.data.chunks_exact(3)) {
                    px[..3].copy_from_slice(sample);
                }
            }
            _ => {}
        }
        adapted
    }

// A soft neutral ramp from the ink to the paper, with a little extra separation for midtone
// rules and small print.
fn neutral(self, gray: u8, alpha: u8) -> [u8; 4] {
    let g = i32::from(gray);
    let ([r0, g0, b0, _], [r1, g1, b1, _]) = (self.ink_color(), self.paper());
    let at = |ink: u8, paper: u8| (i32::from(ink) - (g * (765 + g) * (i32::from(ink) - i32::from(paper)) + 130050).div_euclid(260100)) as u8;
    [at(r0, r1), at(g0, g1), at(b0, b1), alpha]
}

fn night(self, color: AlphaColor<Srgb>, text: bool, highlight: bool) -> AlphaColor<Srgb> {
    let [r, g, blue, alpha] = color.components;
    let spread = r.max(g).max(blue) - r.min(g).min(blue);
    let [l, a, b, _] = color.convert::<Oklab>().components;
    // Near neutrals follow the same ramp as black type and white paper. Reflect lightness
    // on the neutral axis; retain more of the original lightness of saturated chart colours
    // so the bright end of a colour scale still stands out. Highlights need room for ink.
    let accent = (spread * 2.5).min(1.0);
    let gray = ((r * 0.213 + g * 0.715 + blue * 0.072) * 255.0).round() as u8;
    static BASE: LazyLock<[f32; 256]> = LazyLock::new(|| std::array::from_fn(|i| {
        let [r, g, b, _] = PageTheme::Night.neutral(i as u8, 255);
        AlphaColor::<Srgb>::from_rgba8(r, g, b, 255).convert::<Oklab>().components[0]
    }));
    // A near neutral takes the tint of a paper that has one (Night's is too faint to matter).
    let (base, tint, floor) = if self.is_night() {
        (BASE[gray as usize], [0.0; 2], 0.0)
    } else {
        let [neutral, paper, ink] = [self.neutral(gray, 255), self.paper(), self.ink_color()].map(|[r, g, b, _]| rgb8_to_oklab([r, g, b]));
        // On a paper lighter than Night's, as far up from it to its ink as on Night's.
        let floor = paper[0] + (ink[0] - paper[0]) * if highlight { 0.33 } else if text { 0.82 } else { 0.55 };
        (neutral[0], [neutral[1], neutral[2]].map(|v| v * (1.0 - accent)), floor)
    };
    let vivid = if highlight { 0.43 } else if text { 0.76 } else { (0.93 - l * 0.72).max(l * 0.91).max(0.59) };
    let target = base + (vivid.max(floor) - base) * accent;
    // Reducing both chromatic axes together keeps the hue. Clipping RGB instead shifts
    // saturated blues to purple and makes distinct chart series look the same.
    oklab_gamut(target, a + tint[0], b + tint[1], 0.0, 0.0, alpha, 7)
}
}

fn luma([r, g, b]: [u8; 3]) -> u8 {
    ((54 * u16::from(r) + 183 * u16::from(g) + 19 * u16::from(b) + 128) >> 8) as u8
}

fn spread([r, g, b]: [u8; 3]) -> u8 {
    r.max(g).max(b) - r.min(g).min(b)
}

/// Decide on the whole decoded source, before tile clipping, alpha premultiplication or
/// image resampling. Colour spaces (including ICC and CMYK) have already become RGB or gray.
/// Returns true for a mapped single-channel image so expansion can add the paper's blue tint.
pub(super) fn adapt(theme: PageTheme, image: &mut ImageData, alpha: Option<&LumaData>, paper_sized: bool, glyph: bool) -> bool {
    if theme.keep_images() && !paper_sized && !glyph && alpha.is_none() {
        return false;
    }
    let (w, h, pixels) = match image {
        ImageData::Luma(i) => (i.width, i.height, i.data.len()),
        ImageData::Rgb(i) => (i.width, i.height, i.data.len() / 3),
    };
    if pixels == 0 || u64::from(w) * u64::from(h) != pixels as u64 {
        return false;
    }
    if let Some(m) = alpha && (m.data.is_empty() || u64::from(m.width) * u64::from(m.height) != m.data.len() as u64) {
        return false;
    }
    let mut visible = 0;
    let mut transparent = false;
    let mut coloured = 0;
    let mut paper = 0;
    let mut dark = 0;
    // Stratify the samples: a regular stride along a text scan can land between every line.
    let mut seed = 17u32;
    let count = pixels.min(4096);
    for n in 0..count {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let i = ((n as u64 * 65536 + (seed >> 16) as u64) * pixels as u64 / (count as u64 * 65536)) as usize;
        if let Some(mask) = alpha {
            let x = (i as u64 % u64::from(w)) * u64::from(mask.width) / u64::from(w);
            let y = (i as u64 / u64::from(w)) * u64::from(mask.height) / u64::from(h);
            let opacity = mask.data[(y * u64::from(mask.width) + x) as usize];
            transparent |= opacity < 240;
            if opacity < 12 {
                continue;
            }
        }
        let y = match image {
            ImageData::Luma(gray) => gray.data[i],
            ImageData::Rgb(rgb) => {
                let sample = rgb.data.as_chunks::<3>().0[i];
                let y = luma(sample);
                // Cream stock and the pale background plane of a segmented scan are paper.
                coloured += i32::from(spread(sample) > if y >= 200 { 64 } else { 28 });
                y
            }
        };
        visible += 1;
        paper += i32::from(y >= 200);
        dark += i32::from(y <= 80);
    }
    if visible == 0 {
        return false;
    }
    // Require a dominant paper peak and few midtones, or transparent dark line work.
    // A small stamp or highlighter need not disqualify an otherwise neutral page.
    let scan = paper_sized && paper * 100 >= visible * 56 && (paper + dark) * 100 >= visible * 78;
    let drawing = transparent && dark * 100 >= visible * 80;
    if (!scan && !drawing && !glyph) || coloured * 100 > visible * if scan { 8 } else { 1 } {
        return !theme.keep_images() && invert(theme, image);
    }
    // Scanner shadows and off-white stock shouldn't turn into luminous borders.
    let ramp: [[u8; 4]; 256] = std::array::from_fn(|i| {
        let value = if scan { (i.saturating_sub(16) * 255 / 206).min(255) } else { i };
        theme.neutral(value as u8, 255)
    });
    match image {
        ImageData::Luma(_) => map_gray(theme, image, &ramp),
        ImageData::Rgb(rgb) => {
            for sample in rgb.data.as_chunks_mut::<3>().0 {
                let [r, g, b, _] = ramp[luma(*sample) as usize];
                // Ease from paper into coloured marks, rather than leaving a bright fringe
                // where scanner noise crosses a chroma threshold.
                let weight = spread(*sample).saturating_sub(64).min(64);
                *sample = if weight == 0 {
                    [r, g, b]
                } else {
                    let [x, y, z] = *sample;
                    let [u, v, w, _] = theme.ink([x, y, z, 255], false);
                    let t = u16::from(weight);
                    let mix = |a, b| ((u16::from(a) * (64 - t) + u16::from(b) * t) / 64) as u8;
                    [mix(r, u), mix(g, v), mix(b, w)]
                };
            }
            false
        }
    }
}

/// A gray image through `ramp`; what `adapt` returns.
fn map_gray(theme: PageTheme, image: &mut ImageData, ramp: &[[u8; 4]; 256]) -> bool {
    let ImageData::Luma(gray) = image else { return false };
    // Only Night's ramp is a gray plus a constant, which the expansion adds.
    if theme.is_night() {
        for p in &mut gray.data {
            *p = ramp[*p as usize][0];
        }
        return true;
    }
    *image = ImageData::Rgb(RgbData {
        data: gray.data.iter().flat_map(|p| ramp[*p as usize][..3].iter().copied()).collect(),
        width: gray.width,
        height: gray.height,
        interpolate: gray.interpolate,
        scale_factors: gray.scale_factors,
    });
    false
}

/// A photograph or a colour figure from light to dark, its hues kept: white to the paper, black to
/// the ink. What `adapt` returns.
fn invert(theme: PageTheme, image: &mut ImageData) -> bool {
    let ImageData::Rgb(rgb) = image else {
        return map_gray(theme, image, &std::array::from_fn(|i| theme.neutral(i as u8, 255)));
    };
    let [paper, ink] = [theme.paper(), theme.ink_color()].map(|[r, g, b, _]| rgb8_to_oklab([r, g, b]));
    let map = |[r, g, b]: [u8; 3]| {
        if r == g && g == b {
            let [r, g, b, _] = theme.neutral(r, 255);
            return [r, g, b];
        }
        let [l, x, y] = rgb8_to_oklab([r, g, b]);
        // As in `night`: a near neutral has the paper's tint and not its own.
        let accent = (f32::from(spread([r, g, b])) / 255.0 * 2.5).min(1.0);
        let at = |i: usize| ink[i] + (paper[i] - ink[i]) * l;
        let [r, g, b, _] = oklab_gamut(at(0), at(1) + (x - at(1)) * accent, at(2) + (y - at(2)) * accent, at(1), at(2), 1.0, 7).to_rgba8().to_u8_array();
        [r, g, b]
    };
    // Neighbours are often of one colour; a table by a hash of it saves most of the conversions.
    let mut seen: Vec<Option<([u8; 3], [u8; 3])>> = vec![None; 4096];
    for sample in rgb.data.as_chunks_mut::<3>().0 {
        let [r, g, b] = *sample;
        let slot = &mut seen[((u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)).wrapping_mul(2654435761) >> 20) as usize];
        *sample = match *slot {
            Some((of, mapped)) if of == *sample => mapped,
            _ => slot.insert((*sample, map(*sample))).1,
        };
    }
    false
}
