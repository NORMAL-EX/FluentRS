//! ContentDialog —— controls/dev/CommonStyles/ContentDialog_themeresources.xaml（DefaultContentDialogStyle）。
//! 显示/隐藏动画取自模板 DialogShowingStates 的 VisualTransition（同文件 :18-58，相对样式起始行）：
//!   显示：LayoutRoot.Opacity 0→1（Linear，ControlFasterAnimationDuration）；ScaleTransform 1.05→1.0（ControlNormalAnimationDuration，ControlFastOutSlowInKeySpline）。
//!   隐藏：LayoutRoot.Opacity 1→0（Linear，ControlFasterAnimationDuration）；ScaleTransform 1.0→1.05（ControlFastAnimationDuration，同 KeySpline）；隐藏期间 IsHitTestVisible=False。
//!   BackgroundElement RenderTransformOrigin="0.5,0.5"。
use crate::anim::{bezier_ease, parse_duration};
use crate::canvas::Canvas;
use crate::controls::{weight_of, Button};
use crate::geom::*;
use crate::gen::tokens;
use crate::res::*;
use crate::text::Shaped;
use crate::ui::*;

const CD: &StyleDef = &tokens::STYLE_CONTENT_DIALOG;
fn ev(cx: &Ctx, e: Option<&'static str>) -> Val { match e { Some(e) => cx.res.eval(e, CD, &|_| None), None => Val::None } }
fn dur(cx: &Ctx, key: &str) -> f64 { match cx.res.get(key) { Some(R::Str(v)) => parse_duration(v).unwrap_or(0.0), _ => 0.0 } }
fn spline(cx: &Ctx, key: &str) -> [f32; 4] {
    let mut c = [0.0f32; 4];
    if let Some(R::Str(v)) = cx.res.get(key) { for (i, t) in v.split(',').take(4).enumerate() { c[i] = t.trim().parse().unwrap_or(0.0); } }
    c
}
fn thick(cx: &Ctx, key: &str) -> [f32; 4] { cx.res.get(key).and_then(|r| cx.res.v_thick(Val::R(r))).unwrap_or([0.0; 4]) }
fn is_cjk(c: char) -> bool { ('\u{2E80}'..='\u{9FFF}').contains(&c) || ('\u{F900}'..='\u{FAFF}').contains(&c) || ('\u{FF00}'..='\u{FFEF}').contains(&c) }
/// TextWrapping=Wrap：按空格分词贪心换行，CJK 字符之间可断。
fn wrap(cx: &Ctx, text: &str, fs: f32, fw: u16, max_w: f32, max_lines: usize) -> Vec<Shaped> {
    let mut toks: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        if is_cjk(ch) { if !cur.is_empty() { toks.push(std::mem::take(&mut cur)); } toks.push(ch.to_string()); continue; }
        cur.push(ch);
        if ch == ' ' { toks.push(std::mem::take(&mut cur)); }
    }
    if !cur.is_empty() { toks.push(cur); }
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for t in toks {
        let cand = format!("{line}{t}");
        if !line.is_empty() && cx.fonts.shape(cand.trim_end(), fs, fw).width > max_w { lines.push(line.trim_end().to_string()); line = t.trim_start().to_string(); } else { line = cand; }
    }
    if !line.trim().is_empty() { lines.push(line.trim_end().to_string()); }
    lines.truncate(max_lines);
    lines.iter().map(|l| cx.fonts.shape(l, fs, fw)).collect()
}

/// 1=Primary 2=Secondary 3=Close；0=无（Esc）
pub struct Dialog {
    pub title: String, pub content: String, pub buttons: Vec<(Button, u8)>, pub default_btn: u8,
    t_show: f64, t_hide: Option<f64>, until: f64, focus: Option<usize>, capture: Option<usize>,
    pub panel: Rect, top_h: f32, title_lines: Vec<Shaped>, content_lines: Vec<Shaped>,
    /// 面板离屏层与其视觉指纹（弹出 / 关闭动画中面板内容不变，只做缩放与透明度合成）
    pc: Option<Canvas>, pc_key: Option<u64>,
}
impl Dialog {
    pub fn new(cx: &Ctx, title: &str, content: &str, primary: &str, secondary: &str, close: &str, default_btn: u8) -> Dialog {         let mut buttons = Vec::new();
        for (t, id) in [(primary, 1u8), (secondary, 2), (close, 3)] {
            if t.is_empty() { continue; }
            // DefaultButtonStates：默认按钮用 AccentButtonStyle，其余用 PrimaryButtonStyle 等 Setter 的 DefaultButtonStyle
            buttons.push((if id == default_btn { Button::accent(t) } else { Button::new(t) }, id));
        }
        let focus = buttons.iter().position(|(_, id)| *id == default_btn).or(if buttons.is_empty() { None } else { Some(0) });
        let mut d = Dialog { pc: None, pc_key: None, title: title.into(), content: content.into(), buttons, default_btn, t_show: cx.now, t_hide: None, until: 0.0, focus, capture: None,
            panel: Rect::default(), top_h: 0.0, title_lines: Vec::new(), content_lines: Vec::new() };
        if let Some(i) = d.focus { d.buttons[i].0.focused = true; }
        d.until = cx.now + dur(cx, "ControlFasterAnimationDuration").max(dur(cx, "ControlNormalAnimationDuration"));
        d
    }
    pub fn hide(&mut self, cx: &Ctx) {
        if self.t_hide.is_none() { self.t_hide = Some(cx.now); self.until = cx.now + dur(cx, "ControlFasterAnimationDuration").max(dur(cx, "ControlFastAnimationDuration")); }
    }
    pub fn hiding(&self) -> bool { self.t_hide.is_some() }
    pub fn done(&self, now: f64, anim: bool) -> bool { self.t_hide.is_some() && (!anim || now >= self.until) }
    pub fn animating(&self, now: f64) -> bool { now < self.until || self.buttons.iter().any(|(b, _)| b.animating(now)) }
    fn anim(&self, cx: &Ctx) -> (f32, f32) {
        let faster = dur(cx, "ControlFasterAnimationDuration") as f32;
        let ks = spline(cx, "ControlFastOutSlowInKeySpline");
        let f = |t: f32, d: f32| if d <= 0.0 { 1.0 } else { (t / d).clamp(0.0, 1.0) };
        if !cx.anim { return if self.t_hide.is_some() { (0.0, 1.05) } else { (1.0, 1.0) }; }
        match self.t_hide {
            None => { let t = (cx.now - self.t_show) as f32; (f(t, faster), 1.05 + (1.0 - 1.05) * bezier_ease(ks, f(t, dur(cx, "ControlNormalAnimationDuration") as f32))) }
            Some(t0) => { let t = (cx.now - t0) as f32; (1.0 - f(t, faster), 1.0 + (1.05 - 1.0) * bezier_ease(ks, f(t, dur(cx, "ControlFastAnimationDuration") as f32))) }
        }
    }
    pub fn layout(&mut self, cx: &Ctx, win: (f32, f32)) {
        let s = cx.scale;
        let bt = lr_thick(cx.res.v_thick(ev(cx, setter(CD, "BorderThickness"))).unwrap_or([0.0; 4]), s);
        let pad = thick(cx, "ContentDialogPadding");
        let tm = thick(cx, "ContentDialogTitleMargin");
        let sep = lr_thick(thick(cx, "ContentDialogSeparatorThickness"), s);
        let num = |a: &str| cx.res.v_num(ev(cx, attr(CD, "BackgroundElement", a))).unwrap_or(0.0);
        let (minw, maxw, minh, maxh) = (num("MinWidth"), num("MaxWidth"), num("MinHeight"), num("MaxHeight"));
        let tfs = cx.res.v_num(ev(cx, attr(CD, "Title", "FontSize"))).unwrap_or(0.0);
        let tfw = weight_of(cx.res.v_str(ev(cx, attr(CD, "Title", "FontWeight"))));
        let cfs = cx.res.v_num(ev(cx, attr(CD, "Content", "FontSize"))).unwrap_or(0.0);
        let natural = cx.fonts.shape(&self.title, tfs, tfw).width.max(cx.fonts.shape(&self.content, cfs, 400).width);
        // CommandSpace 期望宽 = 各列 EffectiveMinSize 之和（Grid.cpp:792-803 GetDesiredInnerSize）：按钮期望宽之和 + 可见的间隔列
        let spacing = cx.res.num("ContentDialogButtonSpacing").unwrap_or(0.0);
        let n = self.buttons.len();
        let gaps = match n { 3 => 2.0 * spacing, 0 => 0.0, _ => spacing };
        let cmd_w = self.buttons.iter_mut().map(|(b, _)| b.measure(cx).0).sum::<f32>() + gaps;
        let natural = natural.max(cmd_w);
        let chrome_w = bt[0] + bt[2] + pad[0] + pad[2];
        let w = lr_ceil((lr_ceil(natural, s) + chrome_w).clamp(minw, maxw), s);
        let avail = w - chrome_w;
        self.title_lines = wrap(cx, &self.title, tfs, tfw, avail, 2); // Title 模板 ContentPresenter MaxLines="2"
        self.content_lines = wrap(cx, &self.content, cfs, 400, avail, usize::MAX);
        let (_, _, tlh) = cx.fonts.line(tfs, tfw);
        let (_, _, clh) = cx.fonts.line(cfs, 400);
        let th = self.title_lines.len() as f32 * lr_ceil(tlh, s);
        let ch = self.content_lines.len() as f32 * lr_ceil(clh, s);
        let top = pad[1] + th + if th > 0.0 { tm[3] } else { 0.0 } + ch + pad[3] + sep[1] + sep[3];
        let mut bh: f32 = 0.0;
        for (b, _) in self.buttons.iter_mut() { bh = bh.max(b.measure(cx).1); }
        let cmd = if self.buttons.is_empty() { 0.0 } else { pad[1] + bh + pad[3] };
        let h = lr((bt[1] + top + cmd + bt[3]).clamp(minh, maxh), s);
        self.top_h = h - bt[1] - bt[3] - cmd; // DialogSpace 第 0 行为 *，多余高度归内容区
        self.panel = Rect::new(lr((win.0 - w) * 0.5, s), lr((win.1 - h) * 0.5, s), w, h);
        // CommandSpace 列：Primary(*) FirstSpacer SecondaryColumn SecondSpacer(ButtonSpacing) Close(*)；ButtonsVisibilityStates 决定列宽与按钮所在列
        let (cy, cw) = (bt[1] + self.top_h + pad[1], w - chrome_w);
        let cols: Vec<usize> = match n { 3 => vec![0, 2, 4], 2 => vec![0, 4], _ => vec![4] };
        let stars = if n == 3 { 3.0 } else { 2.0 };
        let colw = (cw - gaps) / stars;
        for (k, (b, _)) in self.buttons.iter_mut().enumerate() {
            let slot = match cols[k] { 0 => 0.0, 2 => colw + spacing, _ => cw - colw };
            b.rect = Rect::new(lr(bt[0] + pad[0] + slot, s), lr(cy, s), lr(colw, s), bh);
        }
    }
    fn paint_panel(&mut self, cv: &mut Canvas, cx: &Ctx) {
        let s = cx.scale;
        let (w, h) = (self.panel.w, self.panel.h);
        let bt = lr_thick(cx.res.v_thick(ev(cx, setter(CD, "BorderThickness"))).unwrap_or([0.0; 4]), s);
        let cr = cx.res.v_corner(ev(cx, setter(CD, "CornerRadius"))).unwrap_or([0.0; 4]);
        let bg = cx.res.v_brush(ev(cx, setter(CD, "Background")));
        let bb = cx.res.v_brush(ev(cx, setter(CD, "BorderBrush")));
        paint_border(cv, &BorderSpec { rect: Rect::new(0.0, 0.0, w, h), thickness: bt, corner: cr, background: bg.as_ref(), border: bb.as_ref(), bg_outer: false });
        // 内容区 Grid：ContentDialogTopOverlay 背景 + 底部分隔线（ContentDialogSeparatorThickness / SeparatorBorderBrush）；
        // 上角按外框内半径（geometry.cpp CalculateRoundedCornersRectangle：max(0, r − 半边框)）收进圆角
        let ir = |r: f32| (r - bt[1] * 0.5).max(0.0);
        let top = cx.res.brush("ContentDialogTopOverlay");
        let sepb = cx.res.brush("ContentDialogSeparatorBorderBrush");
        let sep = lr_thick(thick(cx, "ContentDialogSeparatorThickness"), s);
        paint_border(cv, &BorderSpec { rect: Rect::new(bt[0], bt[1], w - bt[0] - bt[2], self.top_h), thickness: sep, corner: [ir(cr[0]), ir(cr[1]), 0.0, 0.0], background: top.as_ref(), border: sepb.as_ref(), bg_outer: true });
        let pad = thick(cx, "ContentDialogPadding");
        let tm = thick(cx, "ContentDialogTitleMargin");
        let fg = cx.res.v_brush(ev(cx, setter(CD, "Foreground"))).and_then(|b| b.solid()).unwrap_or(0);
        let tfs = cx.res.v_num(ev(cx, attr(CD, "Title", "FontSize"))).unwrap_or(0.0);
        let tfw = weight_of(cx.res.v_str(ev(cx, attr(CD, "Title", "FontWeight"))));
        let cfs = cx.res.v_num(ev(cx, attr(CD, "Content", "FontSize"))).unwrap_or(0.0);
        let (ta, _, tlh) = cx.fonts.line(tfs, tfw);
        let (ca, _, clh) = cx.fonts.line(cfs, 400);
        let x = bt[0] + pad[0];
        let mut y = bt[1] + pad[1];
        for l in &self.title_lines { cx.fonts.draw(cv, l, x, lr(y, s) + ta, fg, None); y += lr_ceil(tlh, s); }
        if !self.title_lines.is_empty() { y += tm[3]; }
        for l in &self.content_lines { cx.fonts.draw(cv, l, x, lr(y, s) + ca, fg, None); y += lr_ceil(clh, s); }
        for (b, _) in self.buttons.iter_mut() { b.paint(cv, cx); }
    }
    pub fn paint(&mut self, cv: &mut Canvas, cx: &Ctx, win: (f32, f32)) {
        let s = cx.scale;
        let (op, sc) = self.anim(cx);
        if op <= 0.0 { return; }
        let smoke = cx.res.v_brush(ev(cx, attr(CD, "SmokeLayerBackground", "Fill"))).and_then(|b| b.solid()).unwrap_or(0);
        let a = (((smoke >> 24) as f32) * op).round() as u32;
        cv.fill_rect(Rect::new(0.0, 0.0, win.0, win.1), (a << 24) | (smoke & 0x00FF_FFFF));
        let (pw, ph) = ((self.panel.w * s).round() as u32, (self.panel.h * s).round() as u32);
        let key = {
            let mut v = crate::vis::V::default();
            for (b, _) in &self.buttons { b.vis(&mut v, cx.now); }
            v.f(self.panel.w).f(self.panel.h).f(s).u(cx.res.theme as u64).s(&self.title).s(&self.content);
            v.key()
        };
        let fits = self.pc.as_ref().map(|c| c.pm.width() == pw && c.pm.height() == ph && c.scale == s).unwrap_or(false);
        if !(fits && self.pc_key == Some(key)) {
            let mut pc = match self.pc.take() { Some(mut c) if fits => { c.clear(0); c } _ => Canvas::new(pw, ph, s) };
            self.paint_panel(&mut pc, cx);
            self.pc = Some(pc);
            self.pc_key = Some(key);
        }
        if let Some(pc) = self.pc.as_ref() { cv.composite(pc, self.panel.x * s, self.panel.y * s, sc, op); }
    }
    fn local(&self, e: &Input) -> Input {
        let (dx, dy) = (self.panel.x, self.panel.y);
        match *e { Input::Move(x, y) => Input::Move(x - dx, y - dy), Input::Down(x, y, n) => Input::Down(x - dx, y - dy, n), Input::Up(x, y) => Input::Up(x - dx, y - dy), ref o => o.clone() }
    }
    fn set_focus(&mut self, i: Option<usize>, kbd: bool) {
        for (k, (b, _)) in self.buttons.iter_mut().enumerate() { b.focused = Some(k) == i; b.kbd = kbd && Some(k) == i; }
        self.focus = i;
    }
    /// 返回被触发的按钮（1/2/3），Esc 返回 0。
    pub fn input(&mut self, e: &Input) -> Option<u8> {
        if self.t_hide.is_some() { return None; }
        let le = self.local(e);
        match le {
            Input::Move(..) | Input::Leave => { for (b, _) in self.buttons.iter_mut() { b.input(&le); } None }
            Input::Down(x, y, _) => {
                let hit = self.buttons.iter().position(|(b, _)| b.enabled && b.rect.contains(x, y));
                if let Some(i) = hit { self.capture = Some(i); self.set_focus(Some(i), false); self.buttons[i].0.input(&le); }
                None
            }
            Input::Up(x, y) => {
                let mut r = None;
                if let Some(i) = self.capture.take() { if self.buttons[i].0.input(&le) { r = Some(self.buttons[i].1); } }
                let mv = Input::Move(x, y);
                for (b, _) in self.buttons.iter_mut() { b.input(&mv); }
                r
            }
            Input::Key { vk: 0x09, down: true, shift, .. } => {
                let n = self.buttons.len();
                if n > 0 { let i = match self.focus { None => 0, Some(i) => if shift { (i + n - 1) % n } else { (i + 1) % n } }; self.set_focus(Some(i), true); }
                None
            }
            Input::Key { vk: 0x1B, down: true, .. } => Some(0),
            Input::Key { vk: 0x0D, down: true, .. } if self.focus.is_none() => Some(self.default_btn),
            Input::Key { .. } => { if let Some(i) = self.focus { if self.buttons[i].0.input(&le) { return Some(self.buttons[i].1); } } None }
            _ => None,
        }
    }
}

impl Dialog {
    pub fn vis(&self, v: &mut crate::vis::V, now: f64) {
        for (b, _) in &self.buttons { b.vis(v, now); }
        v.anim(self.animating(now), now).t(self.t_show).t(self.t_hide.unwrap_or(-1.0));
    }
}
