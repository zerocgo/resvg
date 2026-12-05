#[scarf::bridge]
pub mod resvg {
    #[cfg(feature = "system-fonts")]
    use std::sync::OnceLock;
    #[cfg(feature = "text")]
    use std::sync::{Arc, Mutex, MutexGuard};

    use ::resvg::tiny_skia::{Color, Pixmap, PixmapMut, Transform};
    use ::resvg::usvg;
    #[cfg(feature = "text")]
    use ::resvg::usvg::fontdb;
    use scarf::OwnedBytes;

    #[scarf(pod)]
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Size {
        pub width: f32,
        pub height: f32,
    }

    #[scarf(pod)]
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Rect {
        pub x: f32,
        pub y: f32,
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
        Font(String),
    }

    #[scarf(object)]
    pub struct FontDatabase {
        #[cfg(feature = "text")]
        inner: Mutex<Arc<fontdb::Database>>,
    }

    #[scarf(object)]
    pub struct Tree {
        inner: usvg::Tree,
    }

    #[cfg(feature = "system-fonts")]
    fn system_fontdb() -> Arc<fontdb::Database> {
        static DB: OnceLock<Arc<fontdb::Database>> = OnceLock::new();
        Arc::clone(DB.get_or_init(|| {
            let mut db = fontdb::Database::new();
            db.load_system_fonts();
            Arc::new(db)
        }))
    }

    #[cfg(feature = "text")]
    fn parse_tree(
        svg: &[u8],
        fontdb: Option<Arc<fontdb::Database>>,
    ) -> Result<usvg::Tree, ResvgError> {
        let mut opt = usvg::Options::default();
        if let Some(db) = fontdb {
            opt.fontdb = db;
        }
        usvg::Tree::from_data(svg, &opt).map_err(|e| ResvgError::Parse(e.to_string()))
    }

    #[cfg(not(feature = "text"))]
    fn parse_tree(svg: &[u8]) -> Result<usvg::Tree, ResvgError> {
        usvg::Tree::from_data(svg, &usvg::Options::default())
            .map_err(|e| ResvgError::Parse(e.to_string()))
    }

    fn rgba_byte_len(width: u32, height: u32) -> Result<usize, ResvgError> {
        (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or(ResvgError::InvalidDimensions { width, height })
    }

    fn compute_layout_rect(
        x: f32,
        y: f32,
        sw: f32,
        sh: f32,
        opts: RenderOptions,
    ) -> Result<(u32, u32, Transform), ResvgError> {
        let scale = if opts.scale > 0.0 && opts.scale.is_finite() {
            opts.scale
        } else {
            1.0
        };
        if !x.is_finite()
            || !y.is_finite()
            || !sw.is_finite()
            || !sh.is_finite()
            || sw <= 0.0
            || sh <= 0.0
        {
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

        let mut transform = Transform::from_scale(sx, sy);
        if x != 0.0 || y != 0.0 {
            transform = transform.pre_translate(-x, -y);
        }
        Ok((tw, th, transform))
    }

    fn compute_layout(
        src_size: usvg::Size,
        opts: RenderOptions,
    ) -> Result<(u32, u32, Transform), ResvgError> {
        compute_layout_rect(0.0, 0.0, src_size.width(), src_size.height(), opts)
    }

    fn compute_region_layout(
        region: Rect,
        opts: RenderOptions,
    ) -> Result<(u32, u32, Transform), ResvgError> {
        compute_layout_rect(region.x, region.y, region.width, region.height, opts)
    }

    fn render_tree_pixmap(
        tree: &usvg::Tree,
        width: u32,
        height: u32,
        transform: Transform,
        background_rgba: Option<u32>,
    ) -> Result<Pixmap, ResvgError> {
        let mut pixmap =
            Pixmap::new(width, height).ok_or(ResvgError::InvalidDimensions { width, height })?;
        if let Some(rgba) = background_rgba {
            let [r, g, b, a] = rgba.to_be_bytes();
            pixmap.fill(Color::from_rgba8(r, g, b, a));
        }
        ::resvg::render(tree, transform, &mut pixmap.as_mut());
        Ok(pixmap)
    }

    fn render_tree_into(
        tree: &usvg::Tree,
        width: u32,
        height: u32,
        transform: Transform,
        background_rgba: Option<u32>,
        dst: &mut [u8],
    ) -> Result<RasterInfo, ResvgError> {
        let byte_len = rgba_byte_len(width, height)?;
        if dst.len() < byte_len {
            return Err(ResvgError::BufferTooSmall {
                need: byte_len,
                got: dst.len(),
            });
        }
        let target = &mut dst[..byte_len];
        let mut pixmap = PixmapMut::from_bytes(target, width, height)
            .ok_or(ResvgError::InvalidDimensions { width, height })?;
        if let Some(rgba) = background_rgba {
            let [r, g, b, a] = rgba.to_be_bytes();
            pixmap.fill(Color::from_rgba8(r, g, b, a));
        } else {
            pixmap.fill(Color::TRANSPARENT);
        }
        ::resvg::render(tree, transform, &mut pixmap);
        Ok(RasterInfo {
            width,
            height,
            byte_len,
        })
    }

    impl FontDatabase {
        #[cfg(feature = "text")]
        fn lock_db(&self) -> MutexGuard<'_, Arc<fontdb::Database>> {
            self.inner
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        }

        #[cfg(feature = "text")]
        fn snapshot(&self) -> Arc<fontdb::Database> {
            Arc::clone(&self.lock_db())
        }

        #[scarf(export)]
        pub fn new_empty() -> Self {
            Self {
                #[cfg(feature = "text")]
                inner: Mutex::new(Arc::new(fontdb::Database::new())),
            }
        }

        #[scarf(export)]
        pub fn new_system() -> Self {
            #[cfg(feature = "system-fonts")]
            {
                Self {
                    inner: Mutex::new(system_fontdb()),
                }
            }
            #[cfg(not(feature = "system-fonts"))]
            {
                Self::new_empty()
            }
        }

        #[scarf(export)]
        pub fn load_font_data(&self, data: &[u8]) {
            #[cfg(feature = "text")]
            {
                let mut guard = self.lock_db();
                Arc::make_mut(&mut guard).load_font_data(data.to_vec());
            }
            #[cfg(not(feature = "text"))]
            {
                let _ = data;
            }
        }

        #[scarf(export)]
        pub fn load_font_file(&self, path: &str) -> Result<(), ResvgError> {
            #[cfg(any(feature = "system-fonts", feature = "memmap-fonts"))]
            {
                let mut guard = self.lock_db();
                Arc::make_mut(&mut guard)
                    .load_font_file(path)
                    .map_err(|e| ResvgError::Font(e.to_string()))
            }
            #[cfg(all(
                feature = "text",
                not(any(feature = "system-fonts", feature = "memmap-fonts"))
            ))]
            {
                let data = std::fs::read(path).map_err(|e| ResvgError::Font(e.to_string()))?;
                let mut guard = self.lock_db();
                Arc::make_mut(&mut guard).load_font_data(data);
                Ok(())
            }
            #[cfg(not(feature = "text"))]
            {
                let _ = path;
                Err(ResvgError::Font(
                    "zerocgo-resvg built without `text` feature".to_string(),
                ))
            }
        }

        #[scarf(export)]
        pub fn face_count(&self) -> usize {
            #[cfg(feature = "text")]
            {
                self.lock_db().len()
            }
            #[cfg(not(feature = "text"))]
            {
                0
            }
        }
    }

    impl Tree {
        #[scarf(export)]
        pub fn parse(svg: &[u8]) -> Result<Self, ResvgError> {
            #[cfg(feature = "text")]
            let inner = parse_tree(svg, None)?;
            #[cfg(not(feature = "text"))]
            let inner = parse_tree(svg)?;
            Ok(Self { inner })
        }

        #[scarf(export)]
        pub fn parse_with_system_fonts(svg: &[u8]) -> Result<Self, ResvgError> {
            #[cfg(feature = "system-fonts")]
            let inner = parse_tree(svg, Some(system_fontdb()))?;
            #[cfg(all(feature = "text", not(feature = "system-fonts")))]
            let inner = parse_tree(svg, None)?;
            #[cfg(not(feature = "text"))]
            let inner = parse_tree(svg)?;
            Ok(Self { inner })
        }

        #[scarf(export)]
        pub fn parse_with_fonts(svg: &[u8], fonts: &FontDatabase) -> Result<Self, ResvgError> {
            #[cfg(feature = "text")]
            let inner = parse_tree(svg, Some(fonts.snapshot()))?;
            #[cfg(not(feature = "text"))]
            let inner = {
                let _ = fonts;
                parse_tree(svg)?
            };
            Ok(Self { inner })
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
        pub fn node_bbox(&self, id: &str) -> Option<Rect> {
            let bbox = self.inner.node_by_id(id)?.abs_bounding_box()?;
            Some(Rect {
                x: bbox.x(),
                y: bbox.y(),
                width: bbox.width(),
                height: bbox.height(),
            })
        }

        #[scarf(export)]
        pub fn measure(&self, opts: RenderOptions) -> Result<RasterInfo, ResvgError> {
            let (width, height, _) = compute_layout(self.inner.size(), opts)?;
            let byte_len = rgba_byte_len(width, height)?;
            Ok(RasterInfo {
                width,
                height,
                byte_len,
            })
        }

        #[scarf(export)]
        pub fn measure_region(
            &self,
            opts: RenderOptions,
            region: Rect,
        ) -> Result<RasterInfo, ResvgError> {
            let (width, height, _) = compute_region_layout(region, opts)?;
            let byte_len = rgba_byte_len(width, height)?;
            Ok(RasterInfo {
                width,
                height,
                byte_len,
            })
        }

        #[scarf(export)]
        pub fn render_rgba(&self, opts: RenderOptions) -> Result<OwnedBytes, ResvgError> {
            let (width, height, transform) = compute_layout(self.inner.size(), opts)?;
            let pixmap =
                render_tree_pixmap(&self.inner, width, height, transform, opts.background_rgba)?;
            Ok(OwnedBytes::new(pixmap.take()))
        }

        #[scarf(export)]
        pub fn render_rgba_into(
            &self,
            opts: RenderOptions,
            dst: &mut [u8],
        ) -> Result<RasterInfo, ResvgError> {
            let (width, height, transform) = compute_layout(self.inner.size(), opts)?;
            render_tree_into(
                &self.inner,
                width,
                height,
                transform,
                opts.background_rgba,
                dst,
            )
        }

        #[scarf(export)]
        pub fn render_region_rgba(
            &self,
            opts: RenderOptions,
            region: Rect,
        ) -> Result<OwnedBytes, ResvgError> {
            let (width, height, transform) = compute_region_layout(region, opts)?;
            let pixmap =
                render_tree_pixmap(&self.inner, width, height, transform, opts.background_rgba)?;
            Ok(OwnedBytes::new(pixmap.take()))
        }

        #[scarf(export)]
        pub fn render_region_rgba_into(
            &self,
            opts: RenderOptions,
            region: Rect,
            dst: &mut [u8],
        ) -> Result<RasterInfo, ResvgError> {
            let (width, height, transform) = compute_region_layout(region, opts)?;
            render_tree_into(
                &self.inner,
                width,
                height,
                transform,
                opts.background_rgba,
                dst,
            )
        }

        #[scarf(export)]
        pub fn render_png(&self, opts: RenderOptions) -> Result<OwnedBytes, ResvgError> {
            let (width, height, transform) = compute_layout(self.inner.size(), opts)?;
            let pixmap =
                render_tree_pixmap(&self.inner, width, height, transform, opts.background_rgba)?;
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
    use super::resvg::{FitMode, FontDatabase, Rect, RenderOptions, ResvgError, Tree};

    const SAMPLE_SVG: &[u8] =
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="16" viewBox="0 0 32 16">
        <rect x="0" y="0" width="16" height="16" fill="rgb(255,0,0)"/>
        <rect id="hero" x="16" y="0" width="16" height="16" fill="rgb(0,255,0)"/>
    </svg>"#;

    #[test]
    fn renders_and_crops_region() {
        let tree = Tree::parse(SAMPLE_SVG).unwrap();
        let opts = RenderOptions {
            fit: FitMode::Original,
            scale: 1.0,
            background_rgba: None,
        };
        let info = tree.measure(opts).unwrap();
        assert_eq!((info.width, info.height, info.byte_len), (32, 16, 2048));
        let bytes = tree.render_rgba(opts).unwrap();
        assert_eq!(&bytes[0..4], &[255, 0, 0, 255]);

        let bbox = tree.node_bbox("hero").unwrap();
        assert_eq!(
            bbox,
            Rect {
                x: 16.0,
                y: 0.0,
                width: 16.0,
                height: 16.0,
            }
        );
        assert_eq!(tree.node_bbox("missing"), None);

        let mut tile = vec![0u8; 16 * 16 * 4];
        let tile_info = tree.render_region_rgba_into(opts, bbox, &mut tile).unwrap();
        assert_eq!(
            (tile_info.width, tile_info.height, tile_info.byte_len),
            (16, 16, 1024)
        );
        assert_eq!(&tile[0..4], &[0, 255, 0, 255]);
    }

    #[test]
    fn font_database_lifecycle() {
        let empty = FontDatabase::new_empty();
        assert_eq!(empty.face_count(), 0);
        let err = empty.load_font_file("/nonexistent/font.ttf").unwrap_err();
        assert!(matches!(err, ResvgError::Font(_)));

        let tree = Tree::parse_with_fonts(SAMPLE_SVG, &empty).unwrap();
        assert_eq!(tree.size().width, 32.0);
    }
}
