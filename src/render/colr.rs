//! COLRv1 paint-graph rasterization (ttf-parser painter) and color-glyph
//! bitmap conversion for COLRv0/CBDT glyphs returned by swash.

use super::*;

#[derive(Clone)]
pub(super) struct ColorGlyphBitmap {
    pub(super) left: i32,
    pub(super) top: i32,
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) rgba: Vec<u8>,
    pub(super) premultiplied: bool,
}

pub(super) fn color_glyph_bitmap_from_image(image: SwashImage) -> Option<ColorGlyphBitmap> {
    if image.content != SwashContent::Color {
        return None;
    }
    let width = usize::try_from(image.placement.width).ok()?;
    let height = usize::try_from(image.placement.height).ok()?;
    if width == 0
        || height == 0
        || width > config::MAX_COLOR_GLYPH_DIMENSION
        || height > config::MAX_COLOR_GLYPH_DIMENSION
    {
        return None;
    }
    let expected_len = width.checked_mul(height)?.checked_mul(4)?;
    if image.data.len() != expected_len || expected_len > config::MAX_COLOR_GLYPH_CACHE_BYTES {
        return None;
    }
    let premultiplied = matches!(image.source, SwashSource::ColorOutline(_));
    Some(ColorGlyphBitmap {
        left: image.placement.left,
        top: image.placement.top,
        width,
        height,
        rgba: image.data,
        premultiplied,
    })
}

/// Affine map between font units and canvas pixels: `x' = a*x + c*y + e`,
/// `y' = b*x + d*y + f`.
#[derive(Clone, Copy)]
pub(super) struct ColrAffine {
    pub(super) a: f32,
    pub(super) b: f32,
    pub(super) c: f32,
    pub(super) d: f32,
    pub(super) e: f32,
    pub(super) f: f32,
}

impl ColrAffine {
    pub(super) const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    pub(super) fn from_ttf(transform: &ttf_parser::Transform) -> Self {
        Self {
            a: transform.a,
            b: transform.b,
            c: transform.c,
            d: transform.d,
            e: transform.e,
            f: transform.f,
        }
    }

    /// `self` applied after `other`.
    pub(super) fn mul(self, other: Self) -> Self {
        Self {
            a: self.a * other.a + self.c * other.b,
            b: self.b * other.a + self.d * other.b,
            c: self.a * other.c + self.c * other.d,
            d: self.b * other.c + self.d * other.d,
            e: self.a * other.e + self.c * other.f + self.e,
            f: self.b * other.e + self.d * other.f + self.f,
        }
    }

    pub(super) fn apply(self, x: f32, y: f32) -> (f32, f32) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }

    pub(super) fn invert(self) -> Option<Self> {
        let det = self.a * self.d - self.b * self.c;
        if !det.is_finite() || det.abs() < 1e-12 {
            return None;
        }
        let inv = 1.0 / det;
        Some(Self {
            a: self.d * inv,
            b: -self.b * inv,
            c: -self.c * inv,
            d: self.a * inv,
            e: (self.c * self.f - self.d * self.e) * inv,
            f: (self.b * self.e - self.a * self.f) * inv,
        })
    }
}

pub(super) struct ColrOutline {
    mask: Vec<u8>,
    width: usize,
    height: usize,
    left: i32,
    top: i32,
    mask_scale: f32,
    inverse: Option<ColrAffine>,
}

#[derive(Clone)]
pub(super) enum ColrFill {
    Solid([f32; 4]),
    Linear {
        stops: Vec<(f32, [f32; 4])>,
        x0: f32,
        y0: f32,
        dx: f32,
        dy: f32,
        len2: f32,
        extend: ttf_parser::colr::GradientExtend,
    },
    Radial {
        stops: Vec<(f32, [f32; 4])>,
        x0: f32,
        y0: f32,
        r0: f32,
        inv_r: f32,
        extend: ttf_parser::colr::GradientExtend,
    },
    Sweep {
        stops: Vec<(f32, [f32; 4])>,
        cx: f32,
        cy: f32,
        start: f32,
        span: f32,
        extend: ttf_parser::colr::GradientExtend,
    },
}

impl ColrFill {
    pub(super) fn color_at(&self, fx: f32, fy: f32) -> [f32; 4] {
        use ttf_parser::colr::GradientExtend;
        match self {
            Self::Solid(color) => *color,
            Self::Linear {
                stops,
                x0,
                y0,
                dx,
                dy,
                len2,
                extend,
            } => {
                if *len2 <= f32::EPSILON {
                    return Self::stop_color(stops, 0.0);
                }
                let t = ((fx - x0) * dx + (fy - y0) * dy) / len2;
                Self::stop_color(stops, Self::apply_extend(t, *extend))
            }
            Self::Radial {
                stops,
                x0,
                y0,
                r0,
                inv_r,
                extend,
            } => {
                let dist = ((fx - x0) * (fx - x0) + (fy - y0) * (fy - y0)).sqrt();
                let t = (dist - r0) * inv_r;
                Self::stop_color(stops, Self::apply_extend(t, *extend))
            }
            Self::Sweep {
                stops,
                cx,
                cy,
                start,
                span,
                extend,
            } => {
                let angle = (fy - cy).atan2(fx - cx).to_degrees();
                let mut t = if *span > f32::EPSILON {
                    (angle - start) / span
                } else {
                    0.0
                };
                if *extend == GradientExtend::Repeat {
                    t = t.rem_euclid(1.0);
                } else if *extend == GradientExtend::Reflect {
                    let m = t.rem_euclid(2.0);
                    t = if m > 1.0 { 2.0 - m } else { m };
                }
                Self::stop_color(stops, t.clamp(0.0, 1.0))
            }
        }
    }

    pub(super) fn apply_extend(t: f32, extend: ttf_parser::colr::GradientExtend) -> f32 {
        use ttf_parser::colr::GradientExtend;
        match extend {
            GradientExtend::Pad => t.clamp(0.0, 1.0),
            GradientExtend::Repeat => t.rem_euclid(1.0),
            GradientExtend::Reflect => {
                let m = t.rem_euclid(2.0);
                if m > 1.0 {
                    2.0 - m
                } else {
                    m
                }
            }
        }
    }

    pub(super) fn stop_color(stops: &[(f32, [f32; 4])], t: f32) -> [f32; 4] {
        let Some(first) = stops.first() else {
            return [0.0; 4];
        };
        if t <= first.0 {
            return first.1;
        }
        for pair in stops.windows(2) {
            let (o0, c0) = pair[0];
            let (o1, c1) = pair[1];
            if t <= o1 {
                let span = (o1 - o0).max(f32::EPSILON);
                let f = ((t - o0) / span).clamp(0.0, 1.0);
                return [
                    c0[0] + (c1[0] - c0[0]) * f,
                    c0[1] + (c1[1] - c0[1]) * f,
                    c0[2] + (c1[2] - c0[2]) * f,
                    c0[3] + (c1[3] - c0[3]) * f,
                ];
            }
        }
        stops.last().map_or(first.1, |last| last.1)
    }
}

pub(super) fn colr_stops(
    stops: impl Iterator<Item = ttf_parser::colr::ColorStop>,
) -> Vec<(f32, [f32; 4])> {
    let mut collected: Vec<(f32, [f32; 4])> = stops
        .map(|stop| {
            let c = stop.color;
            (
                stop.stop_offset,
                [
                    f32::from(c.red) / 255.0,
                    f32::from(c.green) / 255.0,
                    f32::from(c.blue) / 255.0,
                    f32::from(c.alpha) / 255.0,
                ],
            )
        })
        .collect();
    collected.sort_by(|a, b| a.0.total_cmp(&b.0));
    collected
}

pub(super) fn sample_mask_bilinear(
    mask: &[u8],
    width: usize,
    height: usize,
    x: f32,
    y: f32,
) -> f32 {
    let get = |i: i32, j: i32| -> f32 {
        if i < 0 || j < 0 || i as usize >= width || j as usize >= height {
            return 0.0;
        }
        f32::from(mask[j as usize * width + i as usize]) / 255.0
    };
    let gx = x - 0.5;
    let gy = y - 0.5;
    let x0 = gx.floor() as i32;
    let y0 = gy.floor() as i32;
    let fx = gx - x0 as f32;
    let fy = gy - y0 as f32;
    get(x0, y0) * (1.0 - fx) * (1.0 - fy)
        + get(x0 + 1, y0) * fx * (1.0 - fy)
        + get(x0, y0 + 1) * (1.0 - fx) * fy
        + get(x0 + 1, y0 + 1) * fx * fy
}

/// Bounded COLRv1 painter over a fixed canvas: the glyph origin sits at
/// `(origin_x, origin_y)`, font units scale by `raster_size / units_per_em`
/// with the y axis flipped. Supports solid/linear/radial/sweep fills,
/// transform and clip stacks, and layered compositing (non-Port-Duff and
/// separable blend modes fall back to SourceOver). Gradients use the
/// start-axis/focal-center approximation documented in `ColrFill`.
pub(super) struct ColrPainter<'a> {
    context: &'a mut ScaleContext,
    font_ref: SwashFontRef<'a>,
    units_per_em: f32,
    raster_size: f32,
    width: usize,
    height: usize,
    origin_x: usize,
    origin_y: usize,
    current: ColrAffine,
    transform_stack: Vec<ColrAffine>,
    clips: Vec<Vec<u8>>,
    layers: Vec<(Vec<[f32; 4]>, ttf_parser::colr::CompositeMode)>,
    outline: Option<ColrOutline>,
}

impl<'a> ColrPainter<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        context: &'a mut ScaleContext,
        font_ref: SwashFontRef<'a>,
        units_per_em: f32,
        raster_size: f32,
        width: usize,
        height: usize,
        origin_x: usize,
        origin_y: usize,
    ) -> Self {
        Self {
            context,
            font_ref,
            units_per_em,
            raster_size,
            width,
            height,
            origin_x,
            origin_y,
            current: ColrAffine::IDENTITY,
            transform_stack: Vec::new(),
            clips: Vec::new(),
            layers: vec![(
                vec![[0.0; 4]; width * height],
                ttf_parser::colr::CompositeMode::SourceOver,
            )],
            outline: None,
        }
    }

    pub(super) fn canvas_transform(&self, user: ColrAffine) -> ColrAffine {
        let scale = self.raster_size / self.units_per_em;
        let flip = ColrAffine {
            a: scale,
            b: 0.0,
            c: 0.0,
            d: -scale,
            e: self.origin_x as f32,
            f: self.origin_y as f32,
        };
        flip.mul(user)
    }

    pub(super) fn outline_alpha(&self, outline: &ColrOutline, cx: usize, cy: usize) -> f32 {
        let Some(inverse) = outline.inverse else {
            return 0.0;
        };
        let (fx, fy) = inverse.apply(cx as f32 + 0.5, cy as f32 + 0.5);
        sample_mask_bilinear(
            &outline.mask,
            outline.width,
            outline.height,
            fx * outline.mask_scale - outline.left as f32,
            outline.top as f32 - fy * outline.mask_scale,
        )
    }

    pub(super) fn fill(&mut self, fill: ColrFill) {
        let Some(outline) = self.outline.take() else {
            return;
        };
        let current_inverse = self.canvas_transform(self.current).invert();
        let mut coverage = vec![0.0f32; self.width * self.height];
        for cy in 0..self.height {
            for cx in 0..self.width {
                let idx = cy * self.width + cx;
                let mut alpha = self.outline_alpha(&outline, cx, cy);
                if alpha <= 0.0 {
                    continue;
                }
                for clip in &self.clips {
                    alpha *= f32::from(clip[idx]) / 255.0;
                    if alpha <= 0.0 {
                        break;
                    }
                }
                coverage[idx] = alpha;
            }
        }
        self.outline = Some(outline);
        let Some(layer) = self.layers.last_mut().map(|(buffer, _)| buffer) else {
            return;
        };
        for cy in 0..self.height {
            for cx in 0..self.width {
                let idx = cy * self.width + cx;
                let cov = coverage[idx];
                if cov <= 0.0 {
                    continue;
                }
                let (fx, fy) = current_inverse
                    .map(|inv| inv.apply(cx as f32 + 0.5, cy as f32 + 0.5))
                    .unwrap_or((0.0, 0.0));
                let color = fill.color_at(fx, fy);
                let ea = color[3] * cov;
                if ea <= 0.0 {
                    continue;
                }
                let dst = &mut layer[idx];
                let keep = 1.0 - ea;
                dst[0] = color[0] * ea + dst[0] * keep;
                dst[1] = color[1] * ea + dst[1] * keep;
                dst[2] = color[2] * ea + dst[2] * keep;
                dst[3] = ea + dst[3] * keep;
            }
        }
    }

    pub(super) fn finish(mut self) -> Option<ColorGlyphBitmap> {
        while self.layers.len() > 1 {
            ttf_parser::colr::Painter::pop_layer(&mut self);
        }
        let buffer = &self.layers.first()?.0;
        let (mut min_x, mut min_y) = (self.width, self.height);
        let (mut max_x, mut max_y) = (0usize, 0usize);
        for cy in 0..self.height {
            for cx in 0..self.width {
                if buffer[cy * self.width + cx][3] > 0.004 {
                    min_x = min_x.min(cx);
                    max_x = max_x.max(cx);
                    min_y = min_y.min(cy);
                    max_y = max_y.max(cy);
                }
            }
        }
        if min_x > max_x {
            return None;
        }
        let width = max_x - min_x + 1;
        let height = max_y - min_y + 1;
        if width > 512 || height > 512 || width * height > config::MAX_SIXEL_PIXELS {
            return None;
        }
        let mut rgba = Vec::with_capacity(width * height * 4);
        for cy in min_y..=max_y {
            for cx in min_x..=max_x {
                let px = buffer[cy * self.width + cx];
                let a = px[3].clamp(0.0, 1.0);
                let channel = |pre: f32| -> u8 {
                    if a <= 0.0 {
                        0
                    } else {
                        ((pre / a).clamp(0.0, 1.0) * 255.0).round() as u8
                    }
                };
                rgba.extend_from_slice(&[
                    channel(px[0]),
                    channel(px[1]),
                    channel(px[2]),
                    (a * 255.0).round() as u8,
                ]);
            }
        }
        Some(ColorGlyphBitmap {
            left: min_x as i32 - self.origin_x as i32,
            top: self.origin_y as i32 - min_y as i32,
            width,
            height,
            rgba,
            premultiplied: false,
        })
    }
}

impl ttf_parser::colr::Painter<'_> for ColrPainter<'_> {
    fn outline_glyph(&mut self, glyph_id: ttf_parser::GlyphId) {
        let glyph_id = glyph_id.0;
        let mask_scale = self.raster_size / self.units_per_em;
        let outline = 'build: {
            let mut scaler = self
                .context
                .builder(self.font_ref)
                .size(self.raster_size)
                .hint(false)
                .build();
            let Some(image) =
                SwashRender::new(&[SwashSource::Outline]).render(&mut scaler, glyph_id)
            else {
                break 'build None;
            };
            if image.content != SwashContent::Mask {
                break 'build None;
            }
            let width = usize::try_from(image.placement.width).unwrap_or(0);
            let height = usize::try_from(image.placement.height).unwrap_or(0);
            if width == 0 || height == 0 || width > 512 || height > 512 {
                break 'build None;
            }
            let transform = self.canvas_transform(self.current);
            Some(ColrOutline {
                mask: image.data,
                width,
                height,
                left: image.placement.left,
                top: image.placement.top,
                mask_scale,
                inverse: transform.invert(),
            })
        };
        self.outline = outline;
    }

    fn paint(&mut self, paint: ttf_parser::colr::Paint<'_>) {
        use ttf_parser::colr::Paint;
        let fill = match paint {
            Paint::Solid(color) => ColrFill::Solid([
                f32::from(color.red) / 255.0,
                f32::from(color.green) / 255.0,
                f32::from(color.blue) / 255.0,
                f32::from(color.alpha) / 255.0,
            ]),
            Paint::LinearGradient(g) => ColrFill::Linear {
                stops: colr_stops(g.stops(0, &[])),
                x0: g.x0,
                y0: g.y0,
                dx: g.x1 - g.x0,
                dy: g.y1 - g.y0,
                len2: (g.x1 - g.x0) * (g.x1 - g.x0) + (g.y1 - g.y0) * (g.y1 - g.y0),
                extend: g.extend,
            },
            Paint::RadialGradient(g) => ColrFill::Radial {
                stops: colr_stops(g.stops(0, &[])),
                x0: g.x0,
                y0: g.y0,
                r0: g.r0,
                inv_r: 1.0 / (g.r1 - g.r0).max(f32::EPSILON),
                extend: g.extend,
            },
            Paint::SweepGradient(g) => {
                let span = g.end_angle - g.start_angle;
                ColrFill::Sweep {
                    stops: colr_stops(g.stops(0, &[])),
                    cx: g.center_x,
                    cy: g.center_y,
                    start: g.start_angle,
                    span,
                    extend: g.extend,
                }
            }
        };
        self.fill(fill);
    }

    fn push_clip(&mut self) {
        let mut mask = vec![0u8; self.width * self.height];
        if let Some(outline) = &self.outline {
            for cy in 0..self.height {
                for cx in 0..self.width {
                    mask[cy * self.width + cx] =
                        (self.outline_alpha(outline, cx, cy) * 255.0).round() as u8;
                }
            }
        }
        self.clips.push(mask);
    }

    fn push_clip_box(&mut self, clip_box: ttf_parser::colr::ClipBox) {
        let inverse = self.canvas_transform(self.current).invert();
        let mut mask = vec![0u8; self.width * self.height];
        if let Some(inverse) = inverse {
            for cy in 0..self.height {
                for cx in 0..self.width {
                    let (fx, fy) = inverse.apply(cx as f32 + 0.5, cy as f32 + 0.5);
                    if fx >= clip_box.x_min
                        && fx <= clip_box.x_max
                        && fy >= clip_box.y_min
                        && fy <= clip_box.y_max
                    {
                        mask[cy * self.width + cx] = 255;
                    }
                }
            }
        }
        self.clips.push(mask);
    }

    fn pop_clip(&mut self) {
        self.clips.pop();
    }

    fn push_layer(&mut self, mode: ttf_parser::colr::CompositeMode) {
        self.layers
            .push((vec![[0.0; 4]; self.width * self.height], mode));
    }

    fn pop_layer(&mut self) {
        use ttf_parser::colr::CompositeMode;
        let Some((top, mode)) = self.layers.pop() else {
            return;
        };
        let Some((dst, _)) = self.layers.last_mut() else {
            return;
        };
        for idx in 0..dst.len() {
            let src = top[idx];
            let d = &mut dst[idx];
            *d = match mode {
                CompositeMode::Clear => [0.0; 4],
                CompositeMode::Source => src,
                CompositeMode::Destination => *d,
                CompositeMode::DestinationOver => {
                    let a = d[3] + src[3] * (1.0 - d[3]);
                    [
                        d[0] + src[0] * (1.0 - d[3]),
                        d[1] + src[1] * (1.0 - d[3]),
                        d[2] + src[2] * (1.0 - d[3]),
                        a,
                    ]
                }
                CompositeMode::SourceIn => {
                    [src[0] * d[3], src[1] * d[3], src[2] * d[3], src[3] * d[3]]
                }
                CompositeMode::DestinationIn => {
                    [d[0] * src[3], d[1] * src[3], d[2] * src[3], d[3] * src[3]]
                }
                CompositeMode::SourceOut => {
                    let k = 1.0 - d[3];
                    [src[0] * k, src[1] * k, src[2] * k, src[3] * k]
                }
                CompositeMode::DestinationOut => {
                    let k = 1.0 - src[3];
                    [d[0] * k, d[1] * k, d[2] * k, d[3] * k]
                }
                _ => {
                    let keep = 1.0 - src[3];
                    [
                        src[0] + d[0] * keep,
                        src[1] + d[1] * keep,
                        src[2] + d[2] * keep,
                        src[3] + d[3] * keep,
                    ]
                }
            };
        }
    }

    fn push_transform(&mut self, transform: ttf_parser::Transform) {
        self.transform_stack.push(self.current);
        self.current = self.current.mul(ColrAffine::from_ttf(&transform));
    }

    fn pop_transform(&mut self) {
        self.current = self.transform_stack.pop().unwrap_or(ColrAffine::IDENTITY);
    }
}

/// Parses a face, treating an upstream panic as "not a usable font".
/// ttf-parser has `debug_assert!`s on stream offsets/lengths that crafted
/// TTC/table headers can trip in debug-assertions builds (release builds
/// return `None` cleanly); the frame-level catch_unwind in the app would
/// otherwise turn one malformed local font into a cleared frame on every
/// redraw. Only parsing is guarded: painter bugs must stay loud.
pub(super) fn parse_face(data: &[u8]) -> Option<ttf_parser::Face<'_>> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        ttf_parser::Face::parse(data, 0).ok()
    }))
    .ok()
    .flatten()
}

/// Fuzz entry point: runs the COLRv1 painter over arbitrary font bytes.
/// Any panic in the painter itself is a fuzzer failure (the app's
/// catch_unwind guards only exist at the frame/parser boundaries, not
/// inside the painter); `Face::parse` panics are contained by
/// [`parse_face`], matching its production caller.
#[doc(hidden)]
pub fn fuzz_paint(font_data: &[u8], glyph_id: u16) {
    let Some(face) = parse_face(font_data) else {
        return;
    };
    let Some(font_ref) = SwashFontRef::from_index(font_data, 0) else {
        return;
    };
    let units_per_em = f32::from(face.units_per_em().max(1));
    let mut context = ScaleContext::new();
    let mut painter = ColrPainter::new(&mut context, font_ref, units_per_em, 15.0, 64, 64, 21, 42);
    let _ = face.paint_color_glyph(
        ttf_parser::GlyphId(glyph_id),
        0,
        ttf_parser::RgbaColor::new(255, 255, 255, 255),
        &mut painter,
    );
    let _ = painter.finish();
}

pub(super) fn is_color_emoji_candidate(base: char, tail: &[char]) -> bool {
    let mut chars = std::iter::once(base).chain(tail.iter().copied());
    if chars.clone().any(|ch| ch == '\u{fe0e}') {
        return false;
    }
    let is_keycap =
        tail.contains(&'\u{20e3}') && (base.is_ascii_digit() || matches!(base, '#' | '*'));
    chars.any(is_color_emoji_scalar) || tail.contains(&'\u{fe0f}') || is_keycap
}

pub(super) fn is_color_emoji_candidate_text(text: &str) -> bool {
    let mut chars = text.chars();
    let Some(base) = chars.next() else {
        return false;
    };
    is_color_emoji_candidate(base, &chars.collect::<Vec<_>>())
}

pub(super) fn is_color_emoji_scalar(ch: char) -> bool {
    matches!(ch as u32,
        0x2300..=0x23ff |
        0x2600..=0x27ff |
        0x2b00..=0x2bff |
        0x1f000..=0x1faff |
        0x1fc00..=0x1fffd |
        0x3297..=0x3299)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_color_glyph_bitmap(
    pixels: &mut [u32],
    width: usize,
    height: usize,
    bounds: GlyphBounds,
    x: isize,
    y: isize,
    glyph: &ColorGlyphBitmap,
    x_scale: f32,
    opacity: u8,
) {
    if width == 0
        || height == 0
        || glyph.width == 0
        || glyph.height == 0
        || !x_scale.is_finite()
        || x_scale <= 0.0
    {
        return;
    }
    let clip_left = bounds.x.min(width);
    let clip_right = bounds.x.saturating_add(bounds.width).min(width);
    let clip_top = bounds.y.min(height);
    let clip_bottom = bounds.y.saturating_add(bounds.height).min(height);
    if clip_left >= clip_right || clip_top >= clip_bottom {
        return;
    }
    let scaled_width_f = glyph.width as f32 * x_scale.clamp(0.5, 2.0);
    if !scaled_width_f.is_finite() || scaled_width_f <= 0.0 {
        return;
    }
    let scaled_width = scaled_width_f.ceil().min(usize::MAX as f32) as usize;
    let x_scale = x_scale.clamp(0.5, 2.0);

    for dy in 0..glyph.height {
        let py = y.saturating_add(isize::try_from(dy).unwrap_or(isize::MAX));
        if py < 0 {
            continue;
        }
        let Ok(py) = usize::try_from(py) else {
            continue;
        };
        if py >= clip_bottom {
            break;
        }
        if py < clip_top {
            continue;
        }

        for dx in 0..scaled_width {
            let px = x.saturating_add(isize::try_from(dx).unwrap_or(isize::MAX));
            if px < 0 {
                continue;
            }
            let Ok(px) = usize::try_from(px) else {
                continue;
            };
            if px >= clip_right {
                break;
            }
            if px < clip_left {
                continue;
            }

            // FIX: use saturating_sub to guard against glyph.width == 0
            // (already checked above, but defense-in-depth).
            let source_x =
                ((dx as f32 / x_scale).floor() as usize).min(glyph.width.saturating_sub(1));
            let Some(source_index) = dy
                .checked_mul(glyph.width)
                .and_then(|row| row.checked_add(source_x))
                .and_then(|pixel| pixel.checked_mul(4))
            else {
                continue;
            };
            let Some(rgba) = glyph.rgba.get(source_index..source_index.saturating_add(4)) else {
                continue;
            };
            let Some(index) = py.checked_mul(width).and_then(|row| row.checked_add(px)) else {
                continue;
            };
            if let Some(pixel) = pixels.get_mut(index) {
                *pixel = blend_color_rgba(
                    *pixel,
                    [rgba[0], rgba[1], rgba[2], rgba[3]],
                    glyph.premultiplied,
                    opacity,
                );
            }
        }
    }
}

#[inline(always)]
pub(super) fn blend_color_rgba(
    destination: u32,
    rgba: [u8; 4],
    premultiplied: bool,
    opacity: u8,
) -> u32 {
    let alpha = (u16::from(rgba[3]) * u16::from(opacity) + 127) / 255;
    if alpha == 0 {
        return destination;
    }
    let inverse = 255 - alpha;
    let dst = [
        ((destination >> 16) & 0xff) as u16,
        ((destination >> 8) & 0xff) as u16,
        (destination & 0xff) as u16,
    ];
    let mut out = [0_u8; 3];
    for index in 0..3 {
        let mut source = u16::from(rgba[index]);
        if !premultiplied {
            source = (source * u16::from(rgba[3]) + 127) / 255;
        }
        source = (source * u16::from(opacity) + 127) / 255;
        let channel = source + (dst[index] * inverse + 127) / 255;
        out[index] = channel.min(255) as u8;
    }
    Rgb::new(out[0], out[1], out[2]).packed()
}
