//! 画布：tiny-skia CPU 光栅（唯一光栅器，GPU 永不参与光栅化 → GPU/软件环境逐像素一致）。坐标单位 DIP，xf() 映射到物理像素。
use crate::geom::Rect;
use crate::res::Brush;
use tiny_skia::*;

/// region：局部重绘时只更新的区域（DIP，窗口坐标）；画布本身仍是整窗大小，路径在与整帧绘制完全相同的坐标下光栅化，结果逐位一致。
pub struct Canvas { pub pm: Pixmap, pub scale: f32, pub off: (f32, f32), pub region: Option<Rect> }
pub fn color(argb: u32) -> Color { Color::from_rgba8((argb >> 16) as u8, (argb >> 8) as u8, argb as u8, (argb >> 24) as u8) }
impl Canvas {
    pub fn new(w: u32, h: u32, scale: f32) -> Canvas { Canvas { pm: Pixmap::new(w.max(1), h.max(1)).expect("pixmap"), scale, off: (0.0, 0.0), region: None } }
    /// 区域的像素范围（画布坐标）：x0, y0, x1, y1
    pub fn region_px(&self) -> (u32, u32, u32, u32) {
        let (w, h) = (self.pm.width(), self.pm.height());
        match self.region {
            None => (0, 0, w, h),
            Some(r) => {
                let s = self.scale;
                let f = |v: f32, lim: u32| (v.round().max(0.0) as u32).min(lim);
                (f(r.x * s - self.off.0, w), f(r.y * s - self.off.1, h), f((r.x + r.w) * s - self.off.0, w), f((r.y + r.h) * s - self.off.1, h))
            }
        }
    }
    /// 合成离屏层：src 的像素 (0,0) 对齐本画布像素 (x, y)（整数）；只合成 src 左上 limit 范围内、且落在本画布区域（region）里的部分。
    /// 逐像素 SourceOver，与合成整层后再看该区域的结果相同。
    pub fn composite_aligned(&mut self, src: &Canvas, x: i32, y: i32, limit: (u32, u32)) { self.composite_aligned_in(src, x, y, limit, None) }
    /// 同上，另把目标限制在 dclip（画布像素：x0, y0, x1, y1）之内（如 Expander 内容区）
    pub fn composite_aligned_in(&mut self, src: &Canvas, x: i32, y: i32, limit: (u32, u32), dclip: Option<(i32, i32, i32, i32)>) {
        let (mut rx0, mut ry0, mut rx1, mut ry1) = self.region_px();
        if let Some((cx0, cy0, cx1, cy1)) = dclip {
            rx0 = rx0.max(cx0.max(0) as u32); ry0 = ry0.max(cy0.max(0) as u32);
            rx1 = rx1.min(cx1.max(0) as u32); ry1 = ry1.min(cy1.max(0) as u32);
            if rx1 <= rx0 || ry1 <= ry0 { return; }
        }
        let sx0 = (rx0 as i32 - x).max(0) as u32;
        let sy0 = (ry0 as i32 - y).max(0) as u32;
        let sx1 = ((rx1 as i32 - x).max(0) as u32).min(limit.0).min(src.pm.width());
        let sy1 = ((ry1 as i32 - y).max(0) as u32).min(limit.1).min(src.pm.height());
        if sx1 <= sx0 || sy1 <= sy0 { return; }
        let Some(r) = IntRect::from_ltrb(sx0 as i32, sy0 as i32, sx1 as i32, sy1 as i32) else { return };
        let Some(sub) = src.pm.clone_rect(r) else { return };
        let paint = PixmapPaint { opacity: 1.0, blend_mode: BlendMode::SourceOver, quality: FilterQuality::Nearest };
        self.pm.draw_pixmap(x + sx0 as i32, y + sy0 as i32, sub.as_ref(), &paint, Transform::identity(), None);
    }
    /// 非预乘 ARGB → 画布像素（预乘 RGBA 字节）
    pub fn px_of(argb: u32) -> [u8; 4] { let c = color(argb).premultiply().to_color_u8(); [c.red(), c.green(), c.blue(), c.alpha()] }
    /// 把区域内像素直接写成某颜色（Source 语义，透明也能清）；颜色为非预乘 ARGB
    pub fn clear_region(&mut self, argb: u32) {
        let (x0, y0, x1, y1) = self.region_px();
        let c = color(argb).premultiply().to_color_u8();
        let px = [c.red(), c.green(), c.blue(), c.alpha()];
        let w = self.pm.width();
        let data = self.pm.data_mut();
        for y in y0..y1 { for x in x0..x1 { let i = ((y * w + x) * 4) as usize; data[i..i + 4].copy_from_slice(&px); } }
    }
    pub fn xf(&self) -> Transform { Transform::from_row(self.scale, 0.0, 0.0, self.scale, -self.off.0, -self.off.1) }
    pub fn clear(&mut self, argb: u32) { self.pm.fill(color(argb)); }
    /// 合成一个离屏层：以层中心为原点缩放（RenderTransformOrigin 0.5,0.5），带整体不透明度。x/y 为层左上角像素坐标。
    pub fn composite(&mut self, src: &Canvas, x: f32, y: f32, scale: f32, opacity: f32) {
        let (w, h) = (src.pm.width() as f32, src.pm.height() as f32);
        let t = Transform::from_translate(x + w * 0.5 - self.off.0, y + h * 0.5 - self.off.1).pre_scale(scale, scale).pre_translate(-w * 0.5, -h * 0.5);
        let q = if (scale - 1.0).abs() < 1e-6 { tiny_skia::FilterQuality::Nearest } else { tiny_skia::FilterQuality::Bilinear };
        let paint = tiny_skia::PixmapPaint { opacity: opacity.clamp(0.0, 1.0), blend_mode: tiny_skia::BlendMode::SourceOver, quality: q };
        self.pm.draw_pixmap(0, 0, src.pm.as_ref(), &paint, t, None);
    }
    /// XAML 画刷 → tiny-skia Paint。渐变：MappingMode Absolute/Relative + RelativeTransform（单位框坐标内的 ScaleTransform）。
    pub fn paint(&self, b: &Brush, bounds: Rect) -> Option<Paint<'static>> {
        let mut p = Paint::default();
        p.anti_alias = true;
        match b {
            Brush::Solid(c) => { if c >> 24 == 0 { return None; } p.set_color(color(*c)); }
            Brush::Grad(g) => {
                let map = |q: [f32; 2]| if g.absolute { (bounds.x + q[0], bounds.y + q[1]) } else { (bounds.x + q[0] * bounds.w, bounds.y + q[1] * bounds.h) };
                let (mut s, mut e) = (map(g.start), map(g.end));
                if let Some([sx, sy, cx, cy]) = g.rel {
                    let f = |q: (f32, f32)| {
                        let u = if bounds.w != 0.0 { (q.0 - bounds.x) / bounds.w } else { 0.0 };
                        let v = if bounds.h != 0.0 { (q.1 - bounds.y) / bounds.h } else { 0.0 };
                        (bounds.x + (cx + (u - cx) * sx) * bounds.w, bounds.y + (cy + (v - cy) * sy) * bounds.h)
                    };
                    s = f(s); e = f(e);
                }
                let stops: Vec<GradientStop> = g.stops.iter().map(|(o, c)| GradientStop::new(*o, color(*c))).collect();
                p.shader = LinearGradient::new(Point::from_xy(s.0, s.1), Point::from_xy(e.0, e.1), stops, SpreadMode::Pad, Transform::identity())?;
            }
        }
        Some(p)
    }
    pub fn fill_path(&mut self, path: &Path, b: &Brush, bounds: Rect, rule: FillRule) {
        if let Some(paint) = self.paint(b, bounds) { let t = self.xf(); self.pm.fill_path(path, &paint, rule, t, None); }
    }
    pub fn stroke_path(&mut self, path: &Path, b: &Brush, bounds: Rect, width: f32) {
        if let Some(paint) = self.paint(b, bounds) {
            let st = Stroke { width, ..Stroke::default() };
            let t = self.xf();
            self.pm.stroke_path(path, &paint, &st, t, None);
        }
    }
    pub fn fill_rect(&mut self, r: Rect, argb: u32) {
        if let Some(rr) = tiny_skia::Rect::from_xywh(r.x, r.y, r.w, r.h) { let p = PathBuilder::from_rect(rr); self.fill_path(&p, &Brush::Solid(argb), r, FillRule::Winding); }
    }
    pub fn clip_mask(&self, r: Rect) -> Option<Mask> {
        let mut m = Mask::new(self.pm.width(), self.pm.height())?;
        let rr = tiny_skia::Rect::from_xywh(r.x, r.y, r.w, r.h)?;
        m.fill_path(&PathBuilder::from_rect(rr), FillRule::Winding, true, self.xf());
        Some(m)
    }
}
