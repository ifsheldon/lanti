//! The colours a page is read in: its paper's and its ink's. An appearance of a rendered page,
//! never a property of the document.
//!
//! Light paper (snow, sepia) is the finished page moved from white and black to the two colours
//! ([`PageTheme::finish`]): white in a figure turns to paper with the rest, and every blend in
//! the page is done as it was written. On dark paper each paint is mapped as it is drawn
//! (`hayro/render/night.rs`): photographs keep their colours unless they are to be inverted with
//! the page, and a chart its hues.

/// The paper and the ink, sRGB, and on dark paper whether photographs are inverted too. Two
/// themes of the same colours are the same theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PageTheme {
    paper: [u8; 3],
    ink: [u8; 3],
    invert_images: bool,
}

impl Default for PageTheme {
    fn default() -> Self {
        Self::Original
    }
}

#[allow(non_upper_case_globals, reason = "they were an enum's, and read as one where they are used")]
impl PageTheme {
    pub const Original: Self = Self::new([255; 3], [0; 3]);
    pub const Night: Self = Self::new(Self::DARK_PAPER, Self::DARK_INK);
    /// Dark pages with their photographs inverted too.
    pub const NightInverted: Self = Self { invert_images: true, ..Self::Night };
    pub const Black: Self = Self::new([0; 3], [228; 3]);
    pub const Snow: Self = Self::new([0xe6, 0xeb, 0xf4], [0x2a, 0x31, 0x40]);
    /// Reading mode's sepia.
    pub const Sepia: Self = Self::new(Self::SEPIA_PAPER, Self::SEPIA_INK);

    // The touch view's (`reader-mobile-view`), whose choices are upstream's.
    pub const SEPIA_PAPER: [u8; 3] = [0xf6, 0xee, 0xdb];
    pub const SEPIA_INK: [u8; 3] = [0x3c, 0x2f, 0x1d];
    pub const SAGE_PAPER: [u8; 3] = [0xe3, 0xec, 0xe3];
    pub const SAGE_INK: [u8; 3] = [0x1f, 0x2e, 0x24];
    pub const Sage: Self = Self::new(Self::SAGE_PAPER, Self::SAGE_INK);
    pub const DARK_PAPER: [u8; 3] = [24, 24, 26];
    pub const DARK_INK: [u8; 3] = [216, 216, 218];
    pub const DEFAULT_CUSTOM_PAPER: [u8; 3] = [0xfa, 0xf4, 0xe8];
    pub const DEFAULT_CUSTOM_INK: [u8; 3] = [0x3b, 0x30, 0x26];
    /// The paper and ink pairs its colour editor offers: cream, soft green, pale blue, warm dark,
    /// dark slate, black.
    pub const CUSTOM_SWATCHES: [([u8; 3], [u8; 3]); 6] = [
        (Self::DEFAULT_CUSTOM_PAPER, Self::DEFAULT_CUSTOM_INK),
        ([0xcf, 0xe6, 0xd2], [0x1c, 0x2b, 0x20]),
        ([0xe8, 0xee, 0xf4], [0x1f, 0x29, 0x33]),
        ([0x1f, 0x1c, 0x18], [0xe6, 0xdf, 0xd3]),
        ([0x1e, 0x22, 0x2a], [0xdc, 0xe2, 0xec]),
        ([0, 0, 0], [0xd0, 0xd0, 0xd2]),
    ];
    /// Below this the type is hard to read on the paper (WCAG's for body text).
    pub const MIN_CONTRAST: f32 = 4.5;

    /// The themes with a name, as settings and the command line spell it.
    pub const NAMED: [(&str, Self); 5] = [("original", Self::Original), ("dark", Self::Night), ("black", Self::Black), ("snow", Self::Snow), ("sepia", Self::Sepia)];

    pub const fn new(paper: [u8; 3], ink: [u8; 3]) -> Self {
        Self { paper, ink, invert_images: false }
    }

    pub const fn from_dark(dark: bool) -> Self {
        if dark { Self::Night } else { Self::Original }
    }

    /// Dark pages, their photographs as they are or inverted too.
    pub fn dark(keep_images: bool) -> Self {
        Self::Night.with_keep_images(keep_images)
    }

    pub fn custom(paper: [u8; 3], ink: [u8; 3], keep_images: bool) -> Self {
        Self::new(paper, ink).with_keep_images(keep_images)
    }

    /// The same, its photographs kept as they are or inverted: on light paper always kept.
    #[must_use]
    pub fn with_keep_images(self, keep: bool) -> Self {
        Self { invert_images: !keep && self.is_dark(), ..self }
    }

    pub const fn keep_images(self) -> bool {
        !self.invert_images
    }

    pub fn is_original(self) -> bool {
        self == Self::Original
    }

    /// Two colours of one's own, none of [`Self::NAMED`].
    pub fn is_custom(self) -> bool {
        Self::NAMED.iter().all(|(_, named)| *named != self.with_keep_images(true))
    }

    /// Dark pages' own two colours, whatever becomes of the photographs.
    pub(crate) fn is_night(self) -> bool {
        self.with_keep_images(true) == Self::Night
    }

    /// A name of [`Self::NAMED`], or two colours of one's own, the paper's and the ink's:
    /// `#e8f0e0/#203020`.
    pub fn parse(s: &str) -> Option<Self> {
        if let Some((_, theme)) = Self::NAMED.iter().find(|(name, _)| *name == s) {
            return Some(*theme);
        }
        let hex = |s: &str| {
            let digits = s.trim().strip_prefix('#').filter(|d| d.len() == 6 && d.bytes().all(|b| b.is_ascii_hexdigit()))?;
            u32::from_str_radix(digits, 16).ok().map(unpack)
        };
        let (paper, ink) = s.split_once('/')?;
        Some(Self::new(hex(paper)?, hex(ink)?))
    }

    /// The two colours as [`Self::parse`] reads them, never a name.
    pub fn custom_code(self) -> String {
        let [paper, ink] = [self.paper, self.ink].map(pack);
        format!("#{paper:06x}/#{ink:06x}")
    }

    /// The theme in two whole numbers an `f32` holds: the colours, `0xrrggbb` each, the ink's
    /// below zero (and one less, for black) when photographs are inverted.
    pub fn packed(self) -> [i32; 2] {
        let [paper, ink] = [self.paper, self.ink].map(|c| pack(c) as i32);
        [paper, if self.invert_images { -ink - 1 } else { ink }]
    }

    pub fn from_packed([paper, ink]: [i32; 2]) -> Self {
        let invert_images = ink < 0;
        let ink = if invert_images { -(ink + 1) } else { ink };
        Self { paper: unpack(paper as u32), ink: unpack(ink as u32), invert_images }
    }

    /// Opaque sRGB, also used behind tiles while a page is loading.
    pub const fn paper(self) -> [u8; 4] {
        let [r, g, b] = self.paper;
        [r, g, b, 255]
    }

    /// The colour black type has on the paper.
    pub const fn ink_color(self) -> [u8; 4] {
        let [r, g, b] = self.ink;
        [r, g, b, 255]
    }

    /// Light ink on dark paper.
    pub fn is_dark(self) -> bool {
        let luma = |[r, g, b]: [u8; 3]| 54 * u32::from(r) + 183 * u32::from(g) + 19 * u32::from(b);
        luma(self.paper) < luma(self.ink)
    }

    /// The theme the renderer draws in: a light one is made of the original's finished pixels.
    #[must_use]
    pub fn drawn(self) -> Self {
        if self.is_dark() { self } else { Self::Original }
    }

    /// A finished colour of the original on this theme's light paper, a channel at a time: black
    /// to its ink, white to its paper, in a straight line, so that a colour laid over others comes
    /// out the same whether it is moved before or after. A channel whose ink is the lighter (the
    /// paper being light by its luminance) stays at its ink, as [`Self::light_layers`] leaves it.
    pub(crate) fn on_light_paper(self, [r, g, b, a]: [u8; 4]) -> [u8; 4] {
        let at = |v: u8, i: usize| {
            let (ink, paper) = (u32::from(self.ink[i]), u32::from(self.paper[i].max(self.ink[i])));
            ((ink * (255 - u32::from(v)) + paper * u32::from(v) + 127) / 255) as u8
        };
        [at(r, 0), at(g, 1), at(b, 2), a]
    }

    /// The same as two layers over the finished page, for a rasteriser that has no pixels to go
    /// through: what it is multiplied by, then what is added. `None` when there is nothing to do.
    pub fn light_layers(self) -> Option<[[u8; 3]; 2]> {
        (self.drawn() != self).then(|| [std::array::from_fn(|i| self.paper[i].saturating_sub(self.ink[i])), self.ink])
    }

    /// Straight-alpha RGBA of the original (`w` pixels of every `stride`), as this theme has it.
    pub fn finish(self, px: &mut [u8], w: usize, stride: usize) {
        if self.drawn() == self {
            return;
        }
        let map: [[u8; 3]; 256] = std::array::from_fn(|v| {
            let [r, g, b, _] = self.on_light_paper([v as u8, v as u8, v as u8, 255]);
            [r, g, b]
        });
        for line in px.chunks_mut(stride.max(1) * 4) {
            let end = line.len().min(w * 4);
            for p in line[..end].as_chunks_mut::<4>().0 {
                *p = [map[p[0] as usize][0], map[p[1] as usize][1], map[p[2] as usize][2], p[3]];
            }
        }
    }
}

fn pack([r, g, b]: [u8; 3]) -> u32 {
    u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)
}

fn unpack(c: u32) -> [u8; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}
