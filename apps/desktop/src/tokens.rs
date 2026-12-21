//! The colour tokens of docs/design/visual.md (2.2, its state overlays in 2.2, the elevations of 6)
//! for light and dark, and how they land on the kit (`apply`, called first by `chrome::kit`, so
//! the theme colour's overrides there still win). Everything the app paints reads the kit, so
//! mapping the kit's fields here re-skins it whole; the fields left at OpenCode's values are
//! named in `apply`, each with its reason.
//!
//! Overrides on a clone of OpenCode's kit rather than a theme file of our own: a Rune theme is
//! a 2,500-line JSON of every `--*` token, and its kit is built by OpenCode's private `build`, so
//! a theme of our own would be a copy of both to change some forty fields.
//!
//! Neutrals are one warm hue (paper and ink): no pure white or black in the interface, which
//! leaves the page as the only white on screen. Dark's chrome is `#22201D`, not near-black: after
//! the eye adapts to a white page, words on a near-black surface blur (visual.md 3).

use rune::{Color, Shadow};
use rune_kit::Kit;
use std::sync::OnceLock;

/// visual.md 2.2's tokens, for one appearance.
pub struct Tokens {
    /// The window, the sidebar, the toolbar and the tab bar.
    pub bg_window: Color,
    /// Tables, the details pane, settings.
    pub bg_surface: Color,
    /// Menus, popovers, dialogs, bars that float.
    pub bg_raised: Color,
    /// The ground around the pages.
    pub bg_canvas: Color,
    /// Separators.
    pub border_weak: Color,
    /// Cards' and raised surfaces' edges.
    pub border: Color,
    /// Controls' outlines (fields, an unchecked box).
    pub border_strong: Color,
    pub text_strong: Color,
    pub text: Color,
    pub text_muted: Color,
    pub text_faint: Color,
    /// The accent's fill, white on it (Indigo's; a theme colour's primary replaces it).
    pub accent: Color,
    /// The accent's words, icons and focus ring.
    pub accent_text: Color,
    pub danger: Color,
    pub warning: Color,
    pub success: Color,
}

impl Tokens {
    /// Pointing at something: `text-strong` at 6%.
    pub fn hover(&self) -> Color {
        self.text_strong.alpha(0.06)
    }

    /// Pressed: `text-strong` at 10%.
    pub fn pressed(&self) -> Color {
        self.text_strong.alpha(0.10)
    }
}

/// The tokens for an appearance.
pub fn tokens(dark: bool) -> &'static Tokens {
    static LIGHT: OnceLock<Tokens> = OnceLock::new();
    static DARK: OnceLock<Tokens> = OnceLock::new();
    let c = Color::srgb;
    if dark {
        // Window → ground → page is #22201D → #403E3B → #FFFFFF: the page is 10.7:1 on its
        // ground, where upstream's near-black ground made it 18:1 (visual.md 3.1).
        DARK.get_or_init(|| Tokens {
            bg_window: c(0x22201D),
            bg_surface: c(0x292724),
            bg_raised: c(0x32302C),
            bg_canvas: c(0x403E3B),
            border_weak: c(0x363431),
            border: c(0x494642),
            border_strong: c(0x7D7A75),
            // The brightest words are the paper's colour, not white: the page stays the only white.
            text_strong: c(0xEBE7E0),
            text: c(0xC7C4BD),
            text_muted: c(0xA7A49E),
            text_faint: c(0x83807B),
            accent: c(0x425DAF),
            accent_text: c(0xA5BCF9),
            danger: c(0xF7857D),
            warning: c(0xE6B55D),
            success: c(0x6ECC8A),
        })
    } else {
        LIGHT.get_or_init(|| Tokens {
            bg_window: c(0xF6F4F1),
            bg_surface: c(0xFBFAF7),
            bg_raised: c(0xFEFEFC),
            bg_canvas: c(0xE5E3DE),
            border_weak: c(0xE1DFDB),
            border: c(0xCECCC7),
            border_strong: c(0x898681),
            text_strong: c(0x211C17),
            text: c(0x46423D),
            text_muted: c(0x67625E),
            text_faint: c(0x898581),
            accent: c(0x3D57A9),
            accent_text: c(0x344DA2),
            danger: c(0xBE2323),
            warning: c(0x945A00),
            success: c(0x1A763F),
        })
    }
}

/// A selected row or item, over its surface: the accent's fill at 12% in light, its words'
/// colour at 26% in dark (a fill that dark would be lost on the dark surfaces), in the theme
/// colour chosen; Black and white's neutral accent.
pub fn selected(dark: bool) -> Color {
    let colour = crate::theme_color::chosen();
    let t = tokens(dark);
    if dark {
        crate::theme_color::accent(colour, true).unwrap_or(t.accent_text).alpha(0.26)
    } else {
        crate::theme_color::primary(colour, false).map(|p| p.0).or_else(|| crate::theme_color::accent(colour, false)).unwrap_or(t.accent).alpha(0.12)
    }
}

/// The kit's colours, elevations and dialog, menu and popover surfaces from the tokens.
pub fn apply(k: &mut Kit) {
    let dark = k.dark;
    let t = tokens(dark);
    // Translucent colours are authored for sRGB blending, as the theme's are; a window that
    // blends in linear light gets them re-solved over the window's colour, the surface most
    // overlays sit on.
    let solve = |x: Color| rune::theme::for_blend(x, t.bg_window);
    let opaque = |top: Color, under: Color| rune_kit::over(top, under);
    let c = &mut k.c;

    // Surfaces. The window's (`bg_deep`: the root, the tab bar, the sidebar, settings) is the
    // lowest; `bg_base` is what the app floats over the pages (the find bar, pills, cards, notes),
    // so it's the raised one; `layer_01` is the kit's first layer up (settings' cards), the
    // surface. The frame around the toolbar and pages paints the window's (`chrome::frame`).
    c.page = t.bg_window;
    c.bg_deep = t.bg_window;
    c.bg_base = t.bg_raised;
    c.layer_01 = t.bg_surface;
    // The deeper layers (insets, chips, the chosen settings page) are the states' steps over the
    // surface, opaque: no token names them.
    c.layer_02 = opaque(t.hover(), t.bg_surface);
    c.layer_03 = opaque(t.pressed(), t.bg_surface);
    c.layer_04 = t.border;
    c.surface_base = t.bg_surface;
    c.surface_weak = t.border_weak;
    c.surface_raised = t.bg_raised;
    c.surface_raised_base = t.bg_raised;
    c.surface_raised_hover = opaque(t.hover(), t.bg_raised);
    c.bg_inverse = t.text_strong;
    // Fields and neutral buttons: no pure white in light; dark's stays a wash, warm.
    c.bg_button_neutral = if dark { solve(t.text_strong.alpha(0.06)) } else { t.bg_raised };
    // The primary button without a theme colour (Black and white): ink, paper on it. A theme
    // colour replaces both (`chrome::kit`).
    c.bg_icon_button_contrast = t.text_strong;
    (c.submit_fg, c.submit_icon) = if dark { (t.bg_window, t.bg_window) } else { (t.bg_raised, t.bg_raised) };

    // Words and icons. The kit's `text_base` is most of the interface's words, visual.md's
    // `text`; its `text_strong` (titles) is `text-strong`.
    c.text_strong = t.text_strong;
    c.text_base = t.text;
    c.text_muted = t.text_muted;
    c.text_faint = t.text_faint;
    c.text_weak = t.text_faint;
    c.icon_base = t.text;
    c.icon_muted = t.text_muted;
    c.icon_faint = t.text_faint;
    c.icon_weaker = t.text_faint;
    c.std_icon = t.text_muted;
    c.std_icon_strong = t.text_strong;
    let inverse = if dark { t.bg_window } else { t.bg_raised };
    (c.text_inverse, c.icon_inverse, c.text_invert_strong, c.std_icon_invert) = (inverse, inverse, inverse, inverse);
    // The accent (`bg_accent`, `text_accent`, `icon_accent`, `border_focus`) is the theme
    // colour's, set by `chrome::kit` after this; Indigo's by default.
    (c.bg_accent, c.text_accent, c.icon_accent, c.border_focus) = (t.accent_text, t.accent_text, t.accent_text, t.accent_text);

    // Lines, opaque: the theme's were black or white at 8–20%, grey on the warm surfaces.
    c.border_muted = t.border_weak;
    c.border_weak = t.border_weak;
    c.border_disabled = t.border_weak;
    c.border_base = t.border;
    c.std_border = t.border;
    c.border_strong = t.border_strong;
    c.border_hover = t.border_strong;
    c.border_active = t.border_strong;

    // States over their surface.
    c.hover = solve(t.hover());
    c.pressed = solve(t.pressed());

    // Status colours, on words and icons only (visual.md 2.1); their tinted backgrounds and
    // borders stay the theme's.
    (c.danger.fg, c.danger.icon) = (t.danger, t.danger);
    (c.warning.fg, c.warning.icon) = (t.warning, t.warning);
    (c.success.fg, c.success.icon) = (t.success, t.success);

    // Left as OpenCode has them, on purpose: `text_contrast`/`icon_contrast` (white, on the
    // accent's fill: visual.md's white on it), `contrast_hover`/`contrast_pressed`,
    // `submit_highlight`/`submit_hover` (overlays on the primary's fill), `scrim` (behind a
    // dialog; visual.md doesn't say), `depth_top`/`depth_bottom`, `white`/`black` (what sheens
    // mix from), `knob`/`knob_on` (switch knobs), `bg_contrast` and `surface_float` (the
    // standard appearance's dark surfaces, which the app doesn't use), `surface_hover` and
    // `surface_disabled` (unset in the theme), `info` (no token), and the status colours'
    // `bg`/`border`.

    // Elevation (visual.md 6), each a list of box shadows; a 1 pt ring is a spread with no blur.
    let ring = |color: Color| Shadow { spread: 1.0, color, ..Shadow::default() };
    let drop = |y: f32, blur: f32, color: Color| Shadow { y, blur, color: solve(color), ..Shadow::default() };
    // Light's shadows are ink (#211C17), dark's black.
    let ink = |a: f32| t.text_strong.alpha(a);
    let black = |a: f32| Color::BLACK.alpha(a);
    let e = &mut k.elevation;
    // Paper (the pages, thumbnails, the start screen's) and the frame: in light a 1 pt edge of
    // `text-strong` at 10% and a faint shadow, as the white page and the light ground differ by only
    // 1.28:1; in dark neither, white and the ground part enough (visual.md 3.8).
    e.raised = if dark { vec![] } else { vec![ring(solve(ink(0.10))), drop(1.0, 3.0, ink(0.06))] };
    // Bars that float over the pages (and compact menus, which share it): a 1 pt edge and a
    // shadow, which shows on the white page in dark too (visual.md 3.7).
    e.floating = if dark { vec![ring(t.border), drop(4.0, 16.0, black(0.40))] } else { vec![ring(t.border_weak), drop(4.0, 12.0, ink(0.12))] };
    // Popovers and standard menus: their 1 pt edge is the popover's border (below); dark has no
    // shadow, a raised surface there reads by its lighter fill and edge.
    e.md = if dark { vec![] } else { vec![drop(4.0, 12.0, ink(0.10))] };
    // Dialogs and the cards that stand in for them (the palette, About).
    e.overlay = if dark { vec![ring(t.border), drop(12.0, 32.0, black(0.40))] } else { vec![drop(12.0, 32.0, ink(0.16))] };
    // `button_neutral`, `button_contrast`, `elements`, `switch_*`, `knob` and the fields' shadow
    // stay the theme's: controls' own depth, which visual.md doesn't cover.

    // Overlay surfaces: raised, edged as above, a dialog's corners 12 (visual.md 5). Menus' and
    // popovers' corners stay the kit's 6: they come from `radius.md`, the controls' radius too.
    let edge = if dark { t.border } else { t.border_weak };
    let selected = solve(selected(dark));
    let mut menu = k.metrics.menu.unwrap_or_else(|| rune_kit::MenuMetrics::kit(k));
    (menu.fill, menu.border_color, menu.selected_fill) = (Some(t.bg_raised), Some(edge), Some(selected));
    k.metrics.menu = Some(menu);
    let mut popover = k.metrics.popover.unwrap_or_else(|| rune_kit::PopoverMetrics::kit(k));
    (popover.border_width, popover.border_color) = (1.0, Some(edge));
    k.metrics.popover = Some(popover);
    let dialog = k.metrics.dialog.unwrap_or_else(|| rune_kit::DialogMetrics::kit(k));
    k.metrics.dialog = Some(rune_kit::DialogMetrics { radius: 12.0, fill: Some(t.bg_raised), ..dialog });
    k.blend_over = Some(t.bg_window);
}
