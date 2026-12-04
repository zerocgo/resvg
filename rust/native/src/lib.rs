#[scarf::bridge]
pub mod resvg {
    use std::sync::{Arc, OnceLock};

    use ::resvg::tiny_skia::{Color, Pixmap, PixmapMut, Transform};
    use ::resvg::usvg::{self, fontdb};
    use scarf::OwnedBytes;

    #[scarf(pod)]
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Size {
        pub width: f32,
        pub height: f32,
    }

    #[scarf(pod)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct RasterInfo {
        pub width: u32,
        pub height: u32,
        pub byte_len: usize,
    }

    #[scarf(export)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum FitMode {
        Original,
        Width(u32),
        Height(u32),
        Contain { width: u32, height: u32 },
        Stretch { width: u32, height: u32 },
    }

    #[scarf(record)]
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct RenderOptions {
        pub fit: FitMode,
        pub scale: f32,
        pub background_rgba: Option<u32>,
    }

    #[scarf(export)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum ResvgError {
        Parse(String),
        InvalidDimensions { width: u32, height: u32 },
        BufferTooSmall { need: usize, got: usize },
        Render(String),
    }

    #[scarf(object)]
    pub struct Tree {
        inner: usvg::Tree,
    }

    fn system_fontdb() -> Arc<fontdb::Database> {
        static DB: OnceLock<Arc<fontdb::Database>> = OnceLock::new();
        Arc::clone(DB.get_or_init(|| {
            let mut db = fontdb::Database::new();
            db.load_system_fonts();
            Arc::new(db)
        }))
    }

    fn parse_tree(svg: &[u8], with_fonts: bool) -> Result<usvg::Tree, ResvgError> {
        let mut opt = usvg::Options::default();
        if with_fonts {
            opt.fontdb = system_fontdb();
        }
        usvg::Tree::from_data(svg, &opt).map_err(|e| ResvgError::Parse(e.to_string()))
    }

    fn compute_layout(
        src_size: usvg::Size,
        opts: RenderOptions,
    ) -> Result<(u32, u32, Transform), ResvgError> {
        let scale = if opts.scale > 0.0 && opts.scale.is_finite() {
            opts.scale
        } else {
            1.0
        };
        let sw = src_size.width();
        let sh = src_size.height();
        if sw <= 0.0 || sh <= 0.0 {
            return Err(ResvgError::InvalidDimensions {
                width: 0,
                height: 0,
            });
        }

        let (tw, th, sx, sy) = match opts.fit {
            FitMode::Original => {
                let w = (sw * scale).ceil().max(1.0) as u32;
                let h = (sh * scale).ceil().max(1.0) as u32;
                (w, h, scale, scale)
            }
            FitMode::Width(width) => {
                if width == 0 {
                    return Err(ResvgError::InvalidDimensions { width, height: 0 });
                }
                let s = (width as f32 / sw) * scale;
                let w = (width as f32 * scale).ceil().max(1.0) as u32;
                let h = (sh * s).ceil().max(1.0) as u32;
                (w, h, s, s)
            }
            FitMode::Height(height) => {
                if height == 0 {
                    return Err(ResvgError::InvalidDimensions { width: 0, height });
                }
                let s = (height as f32 / sh) * scale;
                let w = (sw * s).ceil().max(1.0) as u32;
                let h = (height as f32 * scale).ceil().max(1.0) as u32;
                (w, h, s, s)
            }
            FitMode::Contain { width, height } => {
                if width == 0 || height == 0 {
                    return Err(ResvgError::InvalidDimensions { width, height });
                }
                let s = (width as f32 / sw).min(height as f32 / sh) * scale;
                let w = (sw * s).ceil().max(1.0) as u32;
                let h = (sh * s).ceil().max(1.0) as u32;
                (w, h, s, s)
            }
            FitMode::Stretch { width, height } => {
                if width == 0 || height == 0 {
                    return Err(ResvgError::InvalidDimensions { width, height });
                }
                let w = (width as f32 * scale).ceil().max(1.0) as u32;
                let h = (height as f32 * scale).ceil().max(1.0) as u32;
                (w, h, w as f32 / sw, h as f32 / sh)
            }
        };

        Ok((tw, th, Transform::from_scale(sx, sy)))
    }

    fn render_pixmap(tree: &usvg::Tree, opts: RenderOptions) -> Result<Pixmap, ResvgError> {
        let (w, h, transform) = compute_layout(tree.size(), opts)?;
        let mut pixmap = Pixmap::new(w, h).ok_or(ResvgError::InvalidDimensions {
            width: w,
            height: h,
        })?;
        if let Some(rgba) = opts.background_rgba {
            let [r, g, b, a] = rgba.to_be_bytes();
            pixmap.fill(Color::from_rgba8(r, g, b, a));
        }
        ::resvg::render(tree, transform, &mut pixmap.as_mut());
        Ok(pixmap)
    }

    impl Tree {
        #[scarf(export)]
        pub fn parse(svg: &[u8]) -> Result<Self, ResvgError> {
            Ok(Self {
                inner: parse_tree(svg, false)?,
            })
        }

        #[scarf(export)]
        pub fn parse_with_system_fonts(svg: &[u8]) -> Result<Self, ResvgError> {
            Ok(Self {
                inner: parse_tree(svg, true)?,
            })
        }

        #[scarf(export)]
        pub fn size(&self) -> Size {
            let s = self.inner.size();
            Size {
                width: s.width(),
                height: s.height(),
            }
        }

        #[scarf(export)]
        pub fn measure(&self, opts: RenderOptions) -> Result<RasterInfo, ResvgError> {
            let (width, height, _) = compute_layout(self.inner.size(), opts)?;
            let byte_len = (width as usize)
                .checked_mul(height as usize)
                .and_then(|px| px.checked_mul(4))
                .ok_or(ResvgError::InvalidDimensions { width, height })?;
            Ok(RasterInfo {
                width,
                height,
                byte_len,
            })
        }

        #[scarf(export)]
        pub fn render_rgba(&self, opts: RenderOptions) -> Result<OwnedBytes, ResvgError> {
            let pixmap = render_pixmap(&self.inner, opts)?;
            Ok(OwnedBytes::new(pixmap.take()))
        }

        #[scarf(export)]
        pub fn render_rgba_into(
            &self,
            opts: RenderOptions,
            dst: &mut [u8],
        ) -> Result<RasterInfo, ResvgError> {
            let (width, height, transform) = compute_layout(self.inner.size(), opts)?;
            let byte_len = (width as usize)
                .checked_mul(height as usize)
                .and_then(|px| px.checked_mul(4))
                .ok_or(ResvgError::InvalidDimensions { width, height })?;
            if dst.len() < byte_len {
                return Err(ResvgError::BufferTooSmall {
                    need: byte_len,
                    got: dst.len(),
                });
            }
            let target = &mut dst[..byte_len];
            let mut pixmap = PixmapMut::from_bytes(target, width, height)
                .ok_or(ResvgError::InvalidDimensions { width, height })?;
            if let Some(rgba) = opts.background_rgba {
                let [r, g, b, a] = rgba.to_be_bytes();
                pixmap.fill(Color::from_rgba8(r, g, b, a));
            } else {
                pixmap.fill(Color::TRANSPARENT);
            }
            ::resvg::render(&self.inner, transform, &mut pixmap);
            Ok(RasterInfo {
                width,
                height,
                byte_len,
            })
        }

        #[scarf(export)]
        pub fn render_png(&self, opts: RenderOptions) -> Result<OwnedBytes, ResvgError> {
            let pixmap = render_pixmap(&self.inner, opts)?;
            let png = pixmap
                .encode_png()
                .map_err(|e| ResvgError::Render(e.to_string()))?;
            Ok(OwnedBytes::new(png))
        }
    }

    #[scarf(export)]
    pub fn measure(svg: &[u8], opts: RenderOptions) -> Result<RasterInfo, ResvgError> {
        Tree::parse(svg)?.measure(opts)
    }

    #[scarf(export)]
    pub fn render_rgba(svg: &[u8], opts: RenderOptions) -> Result<OwnedBytes, ResvgError> {
        Tree::parse(svg)?.render_rgba(opts)
    }

    #[scarf(export)]
    pub fn render_rgba_into(
        svg: &[u8],
        opts: RenderOptions,
        dst: &mut [u8],
    ) -> Result<RasterInfo, ResvgError> {
        Tree::parse(svg)?.render_rgba_into(opts, dst)
    }

    #[scarf(export)]
    pub fn render_png(svg: &[u8], opts: RenderOptions) -> Result<OwnedBytes, ResvgError> {
        Tree::parse(svg)?.render_png(opts)
    }
}

#[cfg(test)]
mod tests {
    use super::resvg::{FitMode, RenderOptions, Tree};

    const SAMPLE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16">
        <rect x="0" y="0" width="16" height="16" fill="rgb(255,0,0)"/>
    </svg>"#;

    #[test]
    fn renders_red_square() {
        let tree = Tree::parse(SAMPLE_SVG).unwrap();
        let opts = RenderOptions {
            fit: FitMode::Original,
            scale: 1.0,
            background_rgba: None,
        };
        let info = tree.measure(opts).unwrap();
        assert_eq!((info.width, info.height, info.byte_len), (16, 16, 1024));
        let bytes = tree.render_rgba(opts).unwrap();
        assert_eq!(&bytes[0..4], &[255, 0, 0, 255]);
    }
}
