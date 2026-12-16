//! Glyph rasterization and caches: swash color glyphs (incl. the COLRv1
//! fallback), CJK glyphs, and their bounded cache management.

use super::*;

impl Renderer {
    pub(super) fn rasterize_color_glyph(
        &mut self,
        face_index: usize,
        glyph_id: u16,
    ) -> Option<ColorGlyphBitmap> {
        let face = self.color_emoji_fonts.get(face_index)?;
        let font_ref = face.font_ref();
        let mut scaler = self
            .swash_context
            .builder(font_ref)
            .size(self.raster_size)
            .hint(true)
            .build();
        let image = SwashRender::new(&[
            SwashSource::ColorOutline(0),
            SwashSource::ColorBitmap(StrikeWith::BestFit),
        ])
        .render(&mut scaler, glyph_id);
        // Swash covers COLRv0 layers and embedded bitmaps. Fonts whose
        // color glyphs are COLRv1 paint graphs return no image there, so
        // fall back to the bounded ttf-parser painter below.
        match image.and_then(color_glyph_bitmap_from_image) {
            Some(bitmap) => Some(bitmap),
            None => self.rasterize_colrv1_glyph(face_index, glyph_id),
        }
    }

    pub(super) fn rasterize_colrv1_glyph(
        &mut self,
        face_index: usize,
        glyph_id: u16,
    ) -> Option<ColorGlyphBitmap> {
        let face = self.color_emoji_fonts.get(face_index)?;
        let tt_face = parse_face(&face.data)?;
        if !tt_face.is_color_glyph(ttf_parser::GlyphId(glyph_id)) {
            return None;
        }
        let side = (self.raster_size.ceil() as usize)
            .saturating_mul(4)
            .clamp(32, 512);
        let origin_x = side / 3;
        let origin_y = (side * 2) / 3;
        let font_ref = face.font_ref();
        let units_per_em = f32::from(tt_face.units_per_em().max(1));
        let mut painter = ColrPainter::new(
            &mut self.swash_context,
            font_ref,
            units_per_em,
            self.raster_size,
            side,
            side,
            origin_x,
            origin_y,
        );
        tt_face.paint_color_glyph(
            ttf_parser::GlyphId(glyph_id),
            0,
            ttf_parser::RgbaColor::new(255, 255, 255, 255),
            &mut painter,
        )?;
        painter.finish()
    }

    pub(super) fn color_glyph(
        &mut self,
        face_index: usize,
        glyph_id: u16,
    ) -> Option<&ColorGlyphBitmap> {
        let key = (face_index, glyph_id);
        if self.color_glyph_cache.contains_key(&key) {
            #[cfg(feature = "renderer-profile")]
            {
                self.profile.color_glyph_hits = self.profile.color_glyph_hits.saturating_add(1);
            }
        } else {
            #[cfg(feature = "renderer-profile")]
            {
                self.profile.color_glyph_misses = self.profile.color_glyph_misses.saturating_add(1);
            }
            let bitmap = self.rasterize_color_glyph(face_index, glyph_id);
            let bytes = bitmap.as_ref().map_or(0, |glyph| glyph.rgba.len());
            let cache_bytes = if bytes <= config::MAX_COLOR_GLYPH_CACHE_BYTES {
                bytes
            } else {
                0
            };
            self.make_color_glyph_cache_room(cache_bytes);
            if bytes > config::MAX_COLOR_GLYPH_CACHE_BYTES {
                self.color_glyph_cache.insert(key, None);
            } else {
                self.color_glyph_cache_bytes = self.color_glyph_cache_bytes.saturating_add(bytes);
                self.color_glyph_cache.insert(key, bitmap);
            }
            self.color_glyph_cache_order.push_back(key);
        }
        self.color_glyph_cache.get(&key).and_then(Option::as_ref)
    }

    pub(super) fn make_color_glyph_cache_room(&mut self, additional_bytes: usize) {
        while self.color_glyph_cache.len() >= config::MAX_COLOR_GLYPH_CACHE_ENTRIES
            || self
                .color_glyph_cache_bytes
                .saturating_add(additional_bytes)
                > config::MAX_COLOR_GLYPH_CACHE_BYTES
        {
            let Some(key) = self.color_glyph_cache_order.pop_front() else {
                self.color_glyph_cache.clear();
                self.color_glyph_cache_bytes = 0;
                break;
            };
            if let Some(Some(bitmap)) = self.color_glyph_cache.remove(&key) {
                self.color_glyph_cache_bytes = self
                    .color_glyph_cache_bytes
                    .saturating_sub(bitmap.rgba.len());
                #[cfg(feature = "renderer-profile")]
                {
                    self.profile.color_glyph_evictions =
                        self.profile.color_glyph_evictions.saturating_add(1);
                }
            }
        }
    }

    pub(super) fn rasterize_cjk_glyph(&mut self, ch: char) -> Option<GlyphBitmap> {
        let (font_ref, collection_index, units_per_em) = {
            let face = self.cjk_font.as_ref()?;
            (face.font_ref(), face.collection_index, face.units_per_em)
        };
        if !valid_cjk_units_per_em(units_per_em) {
            return None;
        }
        let (glyph_id, advance_width) = {
            let face = rustybuzz::Face::from_slice(font_ref.data, collection_index)?;
            let glyph_id = face.glyph_index(ch)?;
            if glyph_id.0 == 0 {
                return None;
            }
            let advance_units = face.glyph_hor_advance(glyph_id).unwrap_or(units_per_em);
            let advance = f32::from(advance_units) * self.raster_size / f32::from(units_per_em);
            if !advance.is_finite() || advance < 0.0 {
                return None;
            }
            (glyph_id.0, advance)
        };

        let mut scaler = self
            .swash_context
            .builder(font_ref)
            .size(self.raster_size)
            .hint(true)
            .build();
        let image = SwashRender::new(&[SwashSource::Outline]).render(&mut scaler, glyph_id)?;
        if image.content != SwashContent::Mask {
            return None;
        }
        let width = usize::try_from(image.placement.width).ok()?;
        let height = usize::try_from(image.placement.height).ok()?;
        if width == 0
            || height == 0
            || width > config::MAX_CJK_GLYPH_DIMENSION
            || height > config::MAX_CJK_GLYPH_DIMENSION
        {
            return None;
        }
        let expected_len = width.checked_mul(height)?;
        if image.data.len() != expected_len || expected_len > config::MAX_CJK_GLYPH_CACHE_BYTES {
            return None;
        }
        let height_i32 = i32::try_from(height).ok()?;
        let ymin = image.placement.top.checked_sub(height_i32)?;
        Some(GlyphBitmap {
            xmin: image.placement.left,
            ymin,
            advance_width,
            width,
            height,
            bitmap: image.data,
        })
    }

    pub(super) fn cache_cjk_glyph(&mut self, ch: char, glyph: GlyphBitmap) {
        let bytes = glyph.bitmap.len();
        if bytes == 0 || bytes > config::MAX_CJK_GLYPH_CACHE_BYTES {
            return;
        }
        self.make_cjk_glyph_cache_room(bytes);
        self.cjk_glyph_cache_bytes = self.cjk_glyph_cache_bytes.saturating_add(bytes);
        self.cjk_glyph_cache.insert(ch, glyph);
        self.cjk_glyph_cache_order.push_back(ch);
    }

    pub(super) fn make_cjk_glyph_cache_room(&mut self, additional_bytes: usize) {
        while self.cjk_glyph_cache.len() >= config::MAX_CJK_GLYPH_CACHE_ENTRIES
            || self.cjk_glyph_cache_bytes.saturating_add(additional_bytes)
                > config::MAX_CJK_GLYPH_CACHE_BYTES
        {
            let Some(oldest) = self.cjk_glyph_cache_order.pop_front() else {
                self.cjk_glyph_cache.clear();
                self.cjk_glyph_cache_bytes = 0;
                break;
            };
            if let Some(glyph) = self.cjk_glyph_cache.remove(&oldest) {
                self.cjk_glyph_cache_bytes = self
                    .cjk_glyph_cache_bytes
                    .saturating_sub(glyph.bitmap.len());
                #[cfg(feature = "renderer-profile")]
                {
                    self.profile.cjk_evictions = self.profile.cjk_evictions.saturating_add(1);
                }
            }
        }
    }

    pub(super) fn remember_cjk_miss(&mut self, ch: char) {
        if self.cjk_missing_glyphs.contains(&ch) {
            return;
        }
        while self.cjk_missing_glyphs.len() >= config::MAX_CJK_GLYPH_MISS_ENTRIES {
            let Some(oldest) = self.cjk_missing_glyph_order.pop_front() else {
                self.cjk_missing_glyphs.clear();
                break;
            };
            self.cjk_missing_glyphs.remove(&oldest);
        }
        self.cjk_missing_glyphs.insert(ch);
        self.cjk_missing_glyph_order.push_back(ch);
    }

    pub(super) fn cjk_glyph(&mut self, ch: char) -> Option<&GlyphBitmap> {
        if !is_cjk_scalar(ch) {
            return None;
        }
        if self.cjk_glyph_cache.contains_key(&ch) {
            #[cfg(feature = "renderer-profile")]
            {
                self.profile.cjk_hits = self.profile.cjk_hits.saturating_add(1);
            }
            return self.cjk_glyph_cache.get(&ch);
        }

        #[cfg(feature = "renderer-profile")]
        {
            self.profile.cjk_misses = self.profile.cjk_misses.saturating_add(1);
        }

        if self.cjk_font.is_none() || self.cjk_missing_glyphs.contains(&ch) {
            #[cfg(feature = "renderer-profile")]
            if self.cjk_missing_glyphs.contains(&ch) {
                self.profile.cjk_negative_hits = self.profile.cjk_negative_hits.saturating_add(1);
            }
            return None;
        }

        let bitmap = self.rasterize_cjk_glyph(ch);
        if let Some(bitmap) = bitmap {
            self.cache_cjk_glyph(ch, bitmap);
        } else {
            self.remember_cjk_miss(ch);
        }
        self.cjk_glyph_cache.get(&ch)
    }
}
