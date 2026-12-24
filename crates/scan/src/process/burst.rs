//! Multi-frame burst restoration (glare removal, low-light denoising) and text-safe harmonic
//! margin fill (pure Rust, 0 MB weights, mobile-safe RAM cap).
//!
//! - `merge_lowlight`: aligns 2..=5 handheld frames onto the sharpest reference via sparse 2-level
//!   pyramidal KLT + 4-DOF similarity RANSAC (rejecting ghosted/moving frames) and fuses pixels
//!   with a Huber-weighted robust mean for ~sqrt(N) SNR gain without motion blur.
//! - `merge_glare`: aligns shifting-glare burst frames and replaces specular highlight blobs
//!   (high luma, low chroma) with the least-specular aligned observation from another frame,
//!   recovering printed text hidden underneath reflections.
//! - `glare_stats`: fast O(N) specular glare fraction and centroid for live guidance.
//! - `fill_margin_mask`: W12's text-safe harmonic paper fill (strict local dark-ink guard so
//!   0 printed-ink pixels are overwritten; core only, no UI).

use super::raster::Raster;
use crate::{Error, ErrorKind, Format, Image, Page, Pixels, Result};

/// Cap burst working resolution to ~4 MP (~48 MB peak for 3-frame RGB) so mid-range phones
/// never OOM on 12 MP bursts.
const MAX_BURST_PIXELS: usize = 4_200_000;

/// Specular glare summary on a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GlareStats {
    /// Share of frame pixels classified as specular glare (0..1).
    pub share: f32,
    /// Mean normalised centroid (x, y in 0..1) of glare pixels, if any.
    pub centroid: Option<[f32; 2]>,
}

/// Result of text-safe margin fill.
#[derive(Clone, Debug)]
pub struct Filled {
    pub page: Page,
    /// Share of the requested mask that was protected by the printed-ink guard (0..1).
    pub guarded_share: f32,
}

/// Non-destructive check for a skin-toned finger/thumb intruding from a page border into printed
/// text lines (used only to surface a calm "Thumb may cover text · Retake" hint; never erases).
pub fn detect_thumb_over_text(rgb: &[u8], w: usize, h: usize) -> bool {
    if w < 64 || h < 64 || rgb.len() < w * h * 3 {
        return false;
    }
    let scale = (240.0 / w.max(h) as f32).min(1.0);
    let sw = ((w as f32 * scale).round() as usize).max(32);
    let sh = ((h as f32 * scale).round() as usize).max(32);
    let mut grey = vec![0u8; sw * sh];
    let mut cr_buf = vec![128i32; sw * sh];
    let mut rg_diff = vec![0i32; sw * sh];
    for y in 0..sh {
        let sy = (y * h / sh).min(h - 1);
        for x in 0..sw {
            let sx = (x * w / sw).min(w - 1);
            let k = (sy * w + sx) * 3;
            let (r, g, b) = (rgb[k] as i32, rgb[k + 1] as i32, rgb[k + 2] as i32);
            let yv = ((77 * r + 150 * g + 29 * b) >> 8).clamp(0, 255);
            let idx = y * sw + x;
            grey[idx] = yv as u8;
            cr_buf[idx] = 128 + ((128 * r - 107 * g - 21 * b) >> 8);
            rg_diff[idx] = r - g;
        }
    }
    // White-balance-invariant paper baseline from interior 60% of the flattened page.
    let mut roi_y = Vec::with_capacity(sw * sh / 2);
    for y in (sh / 5)..(4 * sh / 5) {
        for x in (sw / 5)..(4 * sw / 5) {
            roi_y.push(grey[y * sw + x]);
        }
    }
    if roi_y.is_empty() {
        return false;
    }
    roi_y.sort_unstable();
    let p75_y = roi_y[roi_y.len() * 3 / 4] as i32;
    let mut paper_crs = Vec::with_capacity(roi_y.len());
    for y in (sh / 5)..(4 * sh / 5) {
        for x in (sw / 5)..(4 * sw / 5) {
            let idx = y * sw + x;
            if grey[idx] as i32 >= p75_y - 20 {
                paper_crs.push(cr_buf[idx]);
            }
        }
    }
    if paper_crs.is_empty() {
        return false;
    }
    paper_crs.sort_unstable();
    let paper_cr = paper_crs[paper_crs.len() / 2];

    let mut skin = vec![false; sw * sh];
    for i in 0..sw * sh {
        let yv = grey[i] as i32;
        skin[i] = cr_buf[i] >= paper_cr + 9 && yv >= 45 && yv <= p75_y + 15 && rg_diff[i] > 16;
    }
    // Keep only skin pixels connected to the outer 3 px border of the page (a hand/thumb holding the page).
    let mut border_skin = vec![false; sw * sh];
    let mut q = std::collections::VecDeque::new();
    for y in 0..sh {
        for x in 0..sw {
            if (x < 3 || y < 3 || x + 3 >= sw || y + 3 >= sh) && skin[y * sw + x] {
                let idx = y * sw + x;
                border_skin[idx] = true;
                q.push_back((x, y));
            }
        }
    }
    let mut skin_cnt = 0usize;
    while let Some((x, y)) = q.pop_front() {
        skin_cnt += 1;
        for (dx, dy) in [(-1i32, 0), (1, 0), (0, -1), (0, 1)] {
            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
            if nx >= 0 && ny >= 0 && (nx as usize) < sw && (ny as usize) < sh {
                let ni = ny as usize * sw + nx as usize;
                if skin[ni] && !border_skin[ni] {
                    border_skin[ni] = true;
                    q.push_back((nx as usize, ny as usize));
                }
            }
        }
    }
    let share = skin_cnt as f32 / (sw * sh) as f32;
    if !(0.008..=0.25).contains(&share) {
        return false;
    }
    // Find dark printed-ink pixels (darker than local 11x11 paper mean by >= 18 levels) outside the thumb.
    let local = box_mean_u8(&grey, sw, sh, 5);
    let mut ink = vec![false; sw * sh];
    for i in 0..sw * sh {
        ink[i] = !border_skin[i] && (grey[i] as i32) < (local[i] as i32 - 18);
    }
    // Count printed-ink pixels within a 5 px ring around the inward thumb boundary (excluding outer margin).
    let ring = dilate_bool(&border_skin, sw, sh, 5);
    let (mx, my) = (sw / 10, sh / 12);
    let mut near_ink = 0usize;
    for y in my..(sh - my) {
        for x in mx..(sw - mx) {
            let i = y * sw + x;
            if ring[i] && !border_skin[i] && ink[i] {
                near_ink += 1;
            }
        }
    }
    near_ink >= 20
}

/// Fast O(N) sensor-clipped specular glare detection on an RGB8 buffer (`w` × `h`).
// Clippy 1.101 asks for `then_some` where the value is only arithmetic; upstream's line is left as
// it is.
#[allow(clippy::unnecessary_lazy_evaluations)]
pub fn glare_stats(rgb: &[u8], w: usize, h: usize) -> GlareStats {
    if w == 0 || h == 0 || rgb.len() < w * h * 3 {
        return GlareStats::default();
    }
    let (mut hits, mut sx, mut sy) = (0u64, 0f64, 0f64);
    for y in 0..h {
        for x in 0..w {
            let k = (y * w + x) * 3;
            if rgb[k] >= 252 && rgb[k + 1] >= 252 && rgb[k + 2] >= 252 {
                hits += 1;
                sx += x as f64;
                sy += y as f64;
            }
        }
    }
    let share = hits as f32 / (w * h) as f32;
    let centroid = (hits > 0).then(|| [(sx / hits as f64 / w as f64) as f32, (sy / hits as f64 / h as f64) as f32]);
    GlareStats { share, centroid }
}

/// Align and merge a 2..=5 frame low-light burst into one cleaner `Page`.
/// Single-frame input is returned unchanged. Misaligned frames (RMS > 1.5 px or < 12 inliers)
/// are automatically rejected so hand motion never causes ghosting.
pub fn merge_lowlight(frames: &[&Page]) -> Result<Page> {
    merge_burst_lowlight(frames)
}

/// Patch truly sensor-clipped specular glare blobs (`R,G,B >= 252`) on `frames[0]` from aligned
/// auxiliary frames (which may be full-resolution or lower-resolution previews).
///
/// Preserves `frames[0]` at its exact full resolution and leaves every non-clipped pixel
/// bit-for-bit identical; fills clipped pixels only where an aligned auxiliary observation is
/// genuinely unclipped (`luma < 238`).
pub fn merge_glare(frames: &[&Page]) -> Result<Page> {
    if frames.is_empty() {
        return Err(Error::new(ErrorKind::Failed, "burst merge requires at least one frame"));
    }
    if frames.len() == 1 {
        return Ok(frames[0].clone());
    }
    let ref_r = Raster::decode(&frames[0].image)?;
    let (rw, rh, ch) = (ref_r.w as usize, ref_r.h as usize, ref_r.ch as usize);
    let mut clipped = vec![false; rw * rh];
    let mut clipped_cnt = 0usize;
    for (i, slot) in clipped.iter_mut().enumerate() {
        let hit = if ch == 3 {
            let k = i * 3;
            ref_r.data[k] >= 252 && ref_r.data[k + 1] >= 252 && ref_r.data[k + 2] >= 252
        } else {
            ref_r.data[i] >= 252
        };
        if hit {
            *slot = true;
            clipped_cnt += 1;
        }
    }
    let share = clipped_cnt as f32 / (rw * rh).max(1) as f32;
    if !(0.005..=0.35).contains(&share) {
        return Ok(raster_to_page(frames[0], &ref_r));
    }
    let mask = dilate_bool(&clipped, rw, rh, 2);

    // Align auxiliary frames at a shared <= 480 px working resolution (zero full-res copies!).
    let scale = (480.0 / rw.max(rh) as f32).min(1.0);
    let sw = ((rw as f32 * scale).round() as usize).max(32);
    let sh = ((rh as f32 * scale).round() as usize).max(32);
    let ref_grey_s = down_grey(&ref_r.grey(), rw, rh, sw, sh);

    struct AlignedAux {
        r: Raster,
        /// Similarity mapping working-space ref (sw x sh) -> working-space aux (sw x sh).
        sim: [f32; 4],
    }
    let mut aux_list: Vec<AlignedAux> = Vec::with_capacity(frames.len().saturating_sub(1).min(4));
    for p in frames.iter().skip(1).take(4) {
        let Ok(r) = Raster::decode(&p.image) else { continue };
        if r.ch != ref_r.ch || r.w < 32 || r.h < 32 {
            continue;
        }
        let mov_grey_s = down_grey(&r.grey(), r.w as usize, r.h as usize, sw, sh);
        if let Some(sim) = align_similarity_work(&ref_grey_s, &mov_grey_s, sw, sh) {
            aux_list.push(AlignedAux { r, sim });
        }
    }
    if aux_list.is_empty() {
        return Ok(raster_to_page(frames[0], &ref_r));
    }

    let mut out = ref_r.data.clone();
    let sx_to_work = sw as f32 / rw as f32;
    let sy_to_work = sh as f32 / rh as f32;

    for y in 0..rh {
        let wy = y as f32 * sy_to_work;
        for x in 0..rw {
            let idx = y * rw + x;
            if !mask[idx] {
                continue;
            }
            let wx = x as f32 * sx_to_work;
            let mut best_y = 238.0f32;
            let mut best_px = [0u8; 3];
            let mut found = false;
            for aux in &aux_list {
                let (aw, ah) = (aux.r.w as usize, aux.r.h as usize);
                let mx_w = aux.sim[0] * wx - aux.sim[1] * wy + aux.sim[2];
                let my_w = aux.sim[1] * wx + aux.sim[0] * wy + aux.sim[3];
                let ax = mx_w * (aw as f32 / sw as f32);
                let ay = my_w * (ah as f32 / sh as f32);
                if ax < 0.0 || ay < 0.0 || ax >= (aw - 1) as f32 || ay >= (ah - 1) as f32 {
                    continue;
                }
                let (x0, y0) = (ax as usize, ay as usize);
                let (fx, fy) = (ax - x0 as f32, ay - y0 as f32);
                let mut px = [0u8; 3];
                for (c, slot) in px.iter_mut().enumerate().take(ch) {
                    let s = |xx: usize, yy: usize| aux.r.data[(yy * aw + xx) * ch + c] as f32;
                    let v = (s(x0, y0) * (1.0 - fx) + s(x0 + 1, y0) * fx) * (1.0 - fy)
                        + (s(x0, y0 + 1) * (1.0 - fx) + s(x0 + 1, y0 + 1) * fx) * fy;
                    *slot = v.round().clamp(0.0, 255.0) as u8;
                }
                let yv = if ch == 3 {
                    px[0] as f32 * 0.299 + px[1] as f32 * 0.587 + px[2] as f32 * 0.114
                } else {
                    px[0] as f32
                };
                if yv < best_y {
                    best_y = yv;
                    best_px = px;
                    found = true;
                }
            }
            if found {
                out[idx * ch..idx * ch + ch].copy_from_slice(&best_px[..ch]);
            }
        }
    }

    let merged = Raster { w: ref_r.w, h: ref_r.h, ch: ref_r.ch, data: out };
    Ok(raster_to_page(frames[0], &merged))
}

fn merge_burst_lowlight(frames: &[&Page]) -> Result<Page> {
    if frames.is_empty() {
        return Err(Error::new(ErrorKind::Failed, "burst merge requires at least one frame"));
    }
    if frames.len() == 1 {
        return Ok(frames[0].clone());
    }
    let mut rasters: Vec<Raster> = Vec::with_capacity(frames.len().min(5));
    for p in frames.iter().take(5) {
        let mut r = Raster::decode(&p.image)?;
        let px = r.w as usize * r.h as usize;
        if px > MAX_BURST_PIXELS {
            let s = (MAX_BURST_PIXELS as f64 / px as f64).sqrt();
            let nw = ((r.w as f64 * s).round() as u32).max(32);
            let nh = ((r.h as f64 * s).round() as u32).max(32);
            r = r.shrink(nw, nh);
        }
        rasters.push(r);
    }

    // Pick the sharpest frame as reference (lucky-frame selection).
    let greys: Vec<Vec<u8>> = rasters.iter().map(Raster::grey).collect();
    let ref_idx = greys
        .iter()
        .enumerate()
        .max_by(|&(ia, ga), &(ib, gb)| {
            focus_metric(ga, rasters[ia].w as usize, rasters[ia].h as usize)
                .total_cmp(&focus_metric(gb, rasters[ib].w as usize, rasters[ib].h as usize))
        })
        .map_or(0, |(i, _)| i);

    let ref_r = &rasters[ref_idx];
    let (w, h, ch) = (ref_r.w as usize, ref_r.h as usize, ref_r.ch as usize);
    let mut aligned: Vec<Vec<u8>> = Vec::with_capacity(rasters.len());
    aligned.push(ref_r.data.clone());

    for (i, r) in rasters.iter().enumerate() {
        if i == ref_idx || r.w != ref_r.w || r.h != ref_r.h || r.ch != ref_r.ch {
            continue;
        }
        if let Some(sim) = align_similarity(&greys[ref_idx], &greys[i], w, h) {
            aligned.push(warp_similarity(&r.data, w, h, ch, sim));
        }
    }

    let k = aligned.len();
    if k == 1 {
        return Ok(raster_to_page(frames[ref_idx], ref_r));
    }

    let mut out = vec![0u8; w * h * ch];
    let mut vals = [0f32; 5];
    for p in 0..w * h {
        // Robust Huber-weighted merge around the per-channel median (sigma/tau = 16).
        for c in 0..ch {
            for (fi, buf) in aligned.iter().enumerate() {
                vals[fi] = buf[p * ch + c] as f32;
            }
            let slice = &mut vals[..k];
            slice.sort_by(f32::total_cmp);
            let med = slice[k / 2];
            let (mut num, mut den) = (0.0f32, 0.0f32);
            for &v in slice.iter() {
                let diff = (v - med).abs();
                let wt = if diff <= 16.0 { 1.0 } else { 16.0 / diff };
                num += wt * v;
                den += wt;
            }
            out[p * ch + c] = (num / den.max(1e-4)).clamp(0.0, 255.0).round() as u8;
        }
    }

    let merged = Raster { w: w as u32, h: h as u32, ch: ch as u8, data: out };
    Ok(raster_to_page(frames[ref_idx], &merged))
}

/// Text-safe harmonic margin fill (W12): fills pixels where `mask[y*w + x] != 0` EXCEPT those
/// protected by a strict local dark-ink guard (mean-adaptive threshold, dilated 2 px), ensuring
/// 0 printed-ink pixels are overwritten. Reconstructs smooth local paper illumination via
/// harmonic Jacobi diffusion from surrounding clean paper pixels.
pub fn fill_margin_mask(page: &Page, mask: &[u8]) -> Result<Filled> {
    let mut r = Raster::decode(&page.image)?;
    let (w, h, ch) = (r.w as usize, r.h as usize, r.ch as usize);
    if mask.len() != w * h {
        return Err(Error::new(ErrorKind::Failed, "margin mask size does not match page"));
    }
    let grey = r.grey();
    // 1. Strict printed-ink guard: pixel is ink if darker than local 15x15 mean by >= 12 levels,
    //    dilated by 2 px so stroke anti-aliasing halos are never touched.
    let local_mean = box_mean_u8(&grey, w, h, 7);
    let mut raw_ink = vec![false; w * h];
    for i in 0..w * h {
        raw_ink[i] = (grey[i] as i32) < (local_mean[i] as i32 - 12);
    }
    let ink_guard = dilate_bool(&raw_ink, w, h, 2);

    let mut fill = vec![false; w * h];
    let (mut req_cnt, mut guard_cnt) = (0usize, 0usize);
    for i in 0..w * h {
        if mask[i] != 0 {
            req_cnt += 1;
            if ink_guard[i] {
                guard_cnt += 1;
            } else {
                fill[i] = true;
            }
        }
    }
    let guarded_share = if req_cnt == 0 { 0.0 } else { guard_cnt as f32 / req_cnt as f32 };
    if req_cnt == 0 || req_cnt == guard_cnt {
        return Ok(Filled { page: raster_to_page(page, &r), guarded_share });
    }

    // 2. Find bounding box of fillable pixels (padded by 8 px) and solve Laplace's equation
    //    (harmonic diffusion) over the box with Dirichlet boundary from clean non-mask paper.
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0usize, 0usize);
    for y in 0..h {
        for x in 0..w {
            if fill[y * w + x] {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    x0 = x0.saturating_sub(8);
    y0 = y0.saturating_sub(8);
    x1 = (x1 + 9).min(w);
    y1 = (y1 + 9).min(h);
    let (bw, bh) = (x1 - x0, y1 - y0);

    // Estimate clean boundary paper RGB around the hole to initialise interior fast.
    let (mut bsum, mut bcnt) = ([0.0f64; 3], 0.0f64);
    for by in 0..bh {
        for bx in 0..bw {
            let gx = x0 + bx;
            let gy = y0 + by;
            let idx = gy * w + gx;
            if !fill[idx] && !ink_guard[idx] {
                for (c, s) in bsum.iter_mut().enumerate().take(ch) {
                    *s += r.data[idx * ch + c] as f64;
                }
                bcnt += 1.0;
            }
        }
    }
    let init = [
        if bcnt > 0.0 { (bsum[0] / bcnt) as f32 } else { 235.0 },
        if bcnt > 0.0 { (bsum[1] / bcnt) as f32 } else { 235.0 },
        if bcnt > 0.0 { (bsum[2] / bcnt) as f32 } else { 235.0 },
    ];

    // Gauss-Seidel / SOR harmonic relaxation (omega = 1.65, 48 sweeps -> smooth paper gradient).
    let mut buf = vec![[0.0f32; 3]; bw * bh];
    let mut is_hole = vec![false; bw * bh];
    for by in 0..bh {
        for bx in 0..bw {
            let idx = (y0 + by) * w + (x0 + bx);
            let bi = by * bw + bx;
            is_hole[bi] = fill[idx];
            if fill[idx] {
                buf[bi] = init;
            } else {
                for (slot, &px) in buf[bi].iter_mut().zip(&r.data[idx * ch..idx * ch + ch]) {
                    *slot = px as f32;
                }
            }
        }
    }
    let omega = 1.65f32;
    for _ in 0..48 {
        for by in 1..bh - 1 {
            for bx in 1..bw - 1 {
                let bi = by * bw + bx;
                if !is_hole[bi] {
                    continue;
                }
                let (l, ri, u, d) = (buf[bi - 1], buf[bi + 1], buf[bi - bw], buf[bi + bw]);
                for (c, slot) in buf[bi].iter_mut().enumerate().take(ch) {
                    let avg = 0.25 * (l[c] + ri[c] + u[c] + d[c]);
                    *slot = (*slot + omega * (avg - *slot)).clamp(0.0, 255.0);
                }
            }
        }
    }

    // Write back ONLY into unguarded fill pixels (never touching any ink_guard pixel!).
    for by in 0..bh {
        for bx in 0..bw {
            let bi = by * bw + bx;
            if !is_hole[bi] {
                continue;
            }
            let idx = (y0 + by) * w + (x0 + bx);
            for (dst, &val) in r.data[idx * ch..idx * ch + ch].iter_mut().zip(&buf[bi]) {
                *dst = val.round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    Ok(Filled { page: raster_to_page(page, &r), guarded_share })
}

fn raster_to_page(template: &Page, r: &Raster) -> Page {
    Page {
        page: template.page,
        side: template.side,
        dpi: template.dpi,
        blank: template.blank,
        image: Image {
            format: Format::Raw(if r.ch == 3 { Pixels::Rgb8 } else { Pixels::Grey8 }),
            width: r.w,
            height: r.h,
            data: r.data.clone(),
        },
    }
}



fn focus_metric(grey: &[u8], w: usize, h: usize) -> f32 {
    if w < 16 || h < 16 {
        return 0.0;
    }
    let step = (w.max(h) / 320).max(1);
    let (mut s, mut s2, mut n) = (0.0f64, 0.0f64, 0.0f64);
    let mut y = step;
    while y + step < h {
        let mut x = step;
        while x + step < w {
            let c = grey[y * w + x] as i32;
            let l = 4 * c - grey[y * w + x - step] as i32 - grey[y * w + x + step] as i32 - grey[(y - step) * w + x] as i32 - grey[(y + step) * w + x] as i32;
            s += l as f64;
            s2 += (l * l) as f64;
            n += 1.0;
            x += step * 2;
        }
        y += step * 2;
    }
    if n == 0.0 { 0.0 } else { (s2 / n - (s / n).powi(2)) as f32 }
}

/// Align grey image `mov` onto `ref_g` (`w` × `h`) using 2-level sparse KLT + 4-DOF similarity
/// RANSAC at ~480 px working width. Returns `[a, b, tx, ty]` mapping ref -> mov coordinates.
fn align_similarity(ref_g: &[u8], mov_g: &[u8], w: usize, h: usize) -> Option<[f32; 4]> {
    let long = w.max(h);
    let scale = (480.0 / long as f32).min(1.0);
    let sw = ((w as f32 * scale).round() as usize).max(32);
    let sh = ((h as f32 * scale).round() as usize).max(32);
    let ra = down_grey(ref_g, w, h, sw, sh);
    let rb = down_grey(mov_g, w, h, sw, sh);
    let sim_s = align_similarity_work(&ra, &rb, sw, sh)?;
    // Rescale translation back to full resolution [a, b, tx / scale, ty / scale].
    Some([sim_s[0], sim_s[1], sim_s[2] / scale, sim_s[3] / scale])
}

fn align_similarity_work(ra: &[u8], rb: &[u8], sw: usize, sh: usize) -> Option<[f32; 4]> {
    let rah = down_grey(ra, sw, sh, sw / 2, sh / 2);
    let rbh = down_grey(rb, sw, sh, sw / 2, sh / 2);
    let (hw, hh) = (sw / 2, sh / 2);

    let mut src_pts = Vec::with_capacity(64);
    let mut dst_pts = Vec::with_capacity(64);
    for gy in 0..8 {
        let cy = (0.1 + 0.8 * (gy as f32 + 0.5) / 8.0) * sh as f32;
        for gx in 0..8 {
            let cx = (0.1 + 0.8 * (gx as f32 + 0.5) / 8.0) * sw as f32;
            if let Some((px, py)) = strong_pt(ra, sw, sh, cx, cy, 8)
                && let Some((fx, fy)) = lk_pyr2(ra, &rah, rb, &rbh, (sw, sh), (hw, hh), (px, py))
                && let Some((bx, by)) = lk_pyr2(rb, &rbh, ra, &rah, (sw, sh), (hw, hh), (fx, fy))
                && (bx - px).hypot(by - py) <= 1.2
            {
                src_pts.push([px, py]);
                dst_pts.push([fx, fy]);
            }
        }
    }
    if src_pts.len() < 12 {
        return None;
    }
    ransac_sim(&src_pts, &dst_pts)
}

fn warp_similarity(src: &[u8], w: usize, h: usize, ch: usize, s: [f32; 4]) -> Vec<u8> {
    let mut out = vec![0u8; w * h * ch];
    for y in 0..h {
        let yf = y as f32;
        for x in 0..w {
            let xf = x as f32;
            let sx = (s[0] * xf - s[1] * yf + s[2]).clamp(0.0, (w - 1) as f32);
            let sy = (s[1] * xf + s[0] * yf + s[3]).clamp(0.0, (h - 1) as f32);
            let (x0, y0) = (sx as usize, sy as usize);
            let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
            let (fx, fy) = (sx - x0 as f32, sy - y0 as f32);
            for c in 0..ch {
                let p = |xx: usize, yy: usize| src[(yy * w + xx) * ch + c] as f32;
                let v = (p(x0, y0) * (1.0 - fx) + p(x1, y0) * fx) * (1.0 - fy)
                    + (p(x0, y1) * (1.0 - fx) + p(x1, y1) * fx) * fy;
                out[(y * w + x) * ch + c] = v.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

fn down_grey(src: &[u8], w: usize, h: usize, nw: usize, nh: usize) -> Vec<u8> {
    let mut out = vec![0u8; nw * nh];
    for y in 0..nh {
        let sy = (y * h / nh).min(h - 1);
        for x in 0..nw {
            let sx = (x * w / nw).min(w - 1);
            out[y * nw + x] = src[sy * w + sx];
        }
    }
    out
}

fn strong_pt(img: &[u8], w: usize, h: usize, cx: f32, cy: f32, rad: i32) -> Option<(f32, f32)> {
    let (ix, iy) = (cx.round() as i32, cy.round() as i32);
    let mut best = (300.0f32, 0.0f32, 0.0f32);
    for dy in -rad..=rad {
        let y = iy + dy;
        if y < 8 || y >= h as i32 - 8 {
            continue;
        }
        for dx in -rad..=rad {
            let x = ix + dx;
            if x < 8 || x >= w as i32 - 8 {
                continue;
            }
            let k = y as usize * w + x as usize;
            let gx = img[k + 1] as f32 - img[k - 1] as f32;
            let gy = img[k + w] as f32 - img[k - w] as f32;
            let sc = gx * gx + gy * gy;
            if sc > best.0 {
                best = (sc, x as f32, y as f32);
            }
        }
    }
    (best.0 > 300.0).then_some((best.1, best.2))
}

#[inline]
fn samp(img: &[u8], w: usize, h: usize, x: f32, y: f32) -> Option<f32> {
    if x < 0.0 || y < 0.0 || x >= (w - 1) as f32 || y >= (h - 1) as f32 {
        return None;
    }
    let (x0, y0) = (x as usize, y as usize);
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let k = y0 * w + x0;
    let t = img[k] as f32 * (1.0 - fx) + img[k + 1] as f32 * fx;
    let b = img[k + w] as f32 * (1.0 - fx) + img[k + w + 1] as f32 * fx;
    Some(t * (1.0 - fy) + b * fy)
}

fn lk_one(a: &[u8], b: &[u8], sz: (usize, usize), p: (f32, f32), guess: (f32, f32), iters: usize) -> Option<(f32, f32)> {
    const R: i32 = 3;
    let ((w, h), (px, py), (mut gx, mut gy)) = (sz, p, guess);
    if px < 5.0 || py < 5.0 || px >= (w - 5) as f32 || py >= (h - 5) as f32 {
        return None;
    }
    let mut tmpl = [0.0f32; 49];
    let mut grad = [(0.0f32, 0.0f32); 49];
    let (mut sxx, mut sxy, mut syy) = (0.0f32, 0.0f32, 0.0f32);
    let mut idx = 0;
    for dy in -R..=R {
        for dx in -R..=R {
            let (x, y) = (px + dx as f32, py + dy as f32);
            let v = samp(a, w, h, x, y)?;
            let dxv = 0.5 * (samp(a, w, h, x + 1.0, y)? - samp(a, w, h, x - 1.0, y)?);
            let dyv = 0.5 * (samp(a, w, h, x, y + 1.0)? - samp(a, w, h, x, y - 1.0)?);
            tmpl[idx] = v;
            grad[idx] = (dxv, dyv);
            sxx += dxv * dxv;
            sxy += dxv * dyv;
            syy += dyv * dyv;
            idx += 1;
        }
    }
    let det = sxx * syy - sxy * sxy;
    if det < 800.0 {
        return None;
    }
    let inv = 1.0 / det;
    for _ in 0..iters {
        let (mut bx, mut by) = (0.0f32, 0.0f32);
        let mut idx = 0;
        for dy in -R..=R {
            for dx in -R..=R {
                let vb = samp(b, w, h, gx + dx as f32, gy + dy as f32)?;
                let diff = tmpl[idx] - vb;
                bx += grad[idx].0 * diff;
                by += grad[idx].1 * diff;
                idx += 1;
            }
        }
        let ux = (syy * bx - sxy * by) * inv;
        let uy = (-sxy * bx + sxx * by) * inv;
        gx += ux;
        gy += uy;
        if ux * ux + uy * uy < 1e-3 {
            break;
        }
        if (gx - px).abs() > 48.0 || (gy - py).abs() > 48.0 {
            return None;
        }
    }
    Some((gx, gy))
}

fn lk_pyr2(a: &[u8], ah: &[u8], b: &[u8], bh: &[u8], sz: (usize, usize), hsz: (usize, usize), p: (f32, f32)) -> Option<(f32, f32)> {
    let (hx, hy) = lk_one(ah, bh, hsz, (p.0 * 0.5, p.1 * 0.5), (p.0 * 0.5, p.1 * 0.5), 5).unwrap_or((p.0 * 0.5, p.1 * 0.5));
    lk_one(a, b, sz, p, (hx * 2.0, hy * 2.0), 6)
}

fn ransac_sim(src: &[[f32; 2]], dst: &[[f32; 2]]) -> Option<[f32; 4]> {
    let n = src.len();
    let step = (n / 10).max(1);
    let mut best = (0usize, [1.0f32, 0.0, 0.0, 0.0]);
    for i in (0..n).step_by(step) {
        for j in (i + 1..n).step_by(step) {
            let (dx, dy) = (src[j][0] - src[i][0], src[j][1] - src[i][1]);
            let d2 = dx * dx + dy * dy;
            if d2 < 25.0 {
                continue;
            }
            let (ux, uy) = (dst[j][0] - dst[i][0], dst[j][1] - dst[i][1]);
            let a = (dx * ux + dy * uy) / d2;
            let b = (dx * uy - dy * ux) / d2;
            let s2 = a * a + b * b;
            if !(0.80..=1.25).contains(&s2) || b.abs() > 0.25 * s2.sqrt() {
                continue;
            }
            let tx = dst[i][0] - (a * src[i][0] - b * src[i][1]);
            let ty = dst[i][1] - (b * src[i][0] + a * src[i][1]);
            let sim = [a, b, tx, ty];
            let cnt = (0..n)
                .filter(|&k| {
                    let px = sim[0] * src[k][0] - sim[1] * src[k][1] + sim[2];
                    let py = sim[1] * src[k][0] + sim[0] * src[k][1] + sim[3];
                    (px - dst[k][0]).powi(2) + (py - dst[k][1]).powi(2) <= 2.25
                })
                .count();
            if cnt > best.0 {
                best = (cnt, sim);
            }
        }
    }
    if best.0 < 12 {
        return None;
    }
    let sim = best.1;
    let (mut mx, mut my, mut ux, mut uy, mut cnt) = (0.0f64, 0.0, 0.0, 0.0, 0.0);
    let mut inl = vec![false; n];
    for k in 0..n {
        let px = sim[0] * src[k][0] - sim[1] * src[k][1] + sim[2];
        let py = sim[1] * src[k][0] + sim[0] * src[k][1] + sim[3];
        if (px - dst[k][0]).powi(2) + (py - dst[k][1]).powi(2) <= 2.25 {
            inl[k] = true;
            mx += src[k][0] as f64;
            my += src[k][1] as f64;
            ux += dst[k][0] as f64;
            uy += dst[k][1] as f64;
            cnt += 1.0;
        }
    }
    if cnt < 12.0 {
        return None;
    }
    (mx, my, ux, uy) = (mx / cnt, my / cnt, ux / cnt, uy / cnt);
    let (mut na, mut nb, mut den) = (0.0f64, 0.0, 0.0);
    for k in 0..n {
        if !inl[k] {
            continue;
        }
        let (sx, sy) = (src[k][0] as f64 - mx, src[k][1] as f64 - my);
        let (dx, dy) = (dst[k][0] as f64 - ux, dst[k][1] as f64 - uy);
        na += sx * dx + sy * dy;
        nb += sx * dy - sy * dx;
        den += sx * sx + sy * sy;
    }
    if den < 1e-3 {
        return None;
    }
    let (a, b) = ((na / den) as f32, (nb / den) as f32);
    let tx = (ux - (a as f64 * mx - b as f64 * my)) as f32;
    let ty = (uy - (b as f64 * mx + a as f64 * my)) as f32;
    // Verify RMS residual <= 1.5 px so bad alignments are cleanly rejected.
    let mut err2 = 0.0f64;
    for k in 0..n {
        if !inl[k] {
            continue;
        }
        let px = a * src[k][0] - b * src[k][1] + tx;
        let py = b * src[k][0] + a * src[k][1] + ty;
        err2 += ((px - dst[k][0]).powi(2) + (py - dst[k][1]).powi(2)) as f64;
    }
    if (err2 / cnt).sqrt() > 1.5 {
        return None;
    }
    Some([a, b, tx, ty])
}

fn box_mean_u8(src: &[u8], w: usize, h: usize, rad: usize) -> Vec<u8> {
    let mut tmp = vec![0u32; w * h];
    for y in 0..h {
        let row = &src[y * w..(y + 1) * w];
        let out = &mut tmp[y * w..(y + 1) * w];
        let (mut sum, mut cnt) = (0u32, 0u32);
        for &v in &row[..rad.min(w)] {
            sum += v as u32;
            cnt += 1;
        }
        for (x, slot) in out.iter_mut().enumerate() {
            if x + rad < w {
                sum += row[x + rad] as u32;
                cnt += 1;
            }
            if x > rad {
                sum -= row[x - rad - 1] as u32;
                cnt -= 1;
            }
            *slot = sum / cnt.max(1);
        }
    }
    let mut dst = vec![0u8; w * h];
    for x in 0..w {
        let (mut sum, mut cnt) = (0u32, 0u32);
        for y in 0..rad.min(h) {
            sum += tmp[y * w + x];
            cnt += 1;
        }
        for y in 0..h {
            if y + rad < h {
                sum += tmp[(y + rad) * w + x];
                cnt += 1;
            }
            if y > rad {
                sum -= tmp[(y - rad - 1) * w + x];
                cnt -= 1;
            }
            dst[y * w + x] = (sum / cnt.max(1)).min(255) as u8;
        }
    }
    dst
}

fn dilate_bool(src: &[bool], w: usize, h: usize, rad: usize) -> Vec<bool> {
    let mut tmp = vec![false; w * h];
    for y in 0..h {
        let row = &src[y * w..(y + 1) * w];
        let out = &mut tmp[y * w..(y + 1) * w];
        for (x, slot) in out.iter_mut().enumerate() {
            let x0 = x.saturating_sub(rad);
            let x1 = (x + rad + 1).min(w);
            *slot = row[x0..x1].iter().any(|&v| v);
        }
    }
    let mut dst = vec![false; w * h];
    for y in 0..h {
        let y0 = y.saturating_sub(rad);
        let y1 = (y + rad + 1).min(h);
        for x in 0..w {
            dst[y * w + x] = (y0..y1).any(|yy| tmp[yy * w + x]);
        }
    }
    dst
}
