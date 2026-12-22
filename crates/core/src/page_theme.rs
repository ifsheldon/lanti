//! The colours a page is read in: its paper's and its ink's. An appearance of a rendered page,
//! never a property of the document.
//!
//! Light paper (snow, sepia) is the finished page moved from white and black to the two colours
//! ([`PageTheme::finish`]): white in a figure turns to paper with the rest, and every blend in
//! the page is done as it was written. On dark paper each paint is mapped as it is drawn
//! (`hayro/render/night.rs`): photographs keep their colours, and a chart its hues.

/// The paper and the ink, sRGB. Two themes of the same colours are the same theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PageTheme {
    paper: [u8; 3],
    ink: [u8; 3],
}

impl Default for PageTheme {
    fn default() -> Self {
        Self::Original
    }
}

#[allow(non_upper_case_globals, reason = "they were an enum's, and read as one where they are used")]
impl PageTheme {
    pub const Original: Self = Self::new([255; 3], [0; 3]);
    pub const Night: Self = Self::new([24, 24, 26], [216, 216, 218]);
    pub const Black: Self = Self::new([0; 3], [228; 3]);
    pub const Snow: Self = Self::new([0xe6, 0xeb, 0xf4], [0x2a, 0x31, 0x40]);
    /// Reading mode's sepia.
    pub const Sepia: Self = Self::new([0xf6, 0xee, 0xdb], [0x3c, 0x2f, 0x1d]);

    /// The themes with a name, as settings and the command line spell it.
    pub const NAMED: [(&str, Self); 5] = [("original", Self::Original), ("dark", Self::Night), ("black", Self::Black), ("snow", Self::Snow), ("sepia", Self::Sepia)];

    pub const fn new(paper: [u8; 3], ink: [u8; 3]) -> Self {
        Self { paper, ink }
    }

    pub const fn from_dark(dark: bool) -> Self {
        if dark { Self::Night } else { Self::Original }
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
        let [paper, ink] = self.packed();
        format!("#{paper:06x}/#{ink:06x}")
    }

    /// The two colours, `0xrrggbb` each: whole numbers an `f32` holds.
    pub fn packed(self) -> [u32; 2] {
        [self.paper, self.ink].map(|[r, g, b]| u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b))
    }

    pub fn from_packed([paper, ink]: [u32; 2]) -> Self {
        Self::new(unpack(paper), unpack(ink))
    }

    /// Opaque sRGB, also used behind tiles while a page is loading.
    pub const fn paper(self) -> [u8; 4] {
        let [r, g, b] = self.paper;
        [r, g, b, 255]
    }

    /// The colour black type has on the paper.
    pub const fn type_color(self) -> [u8; 4] {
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

fn unpack(c: u32) -> [u8; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}
