//! 控件 —— 全部由 gen::tokens 样式表驱动：视觉状态 → 模板元素属性 → TemplateBinding → Style Setter → 主题资源。
//! Button = DefaultButtonStyle；CheckBox = DefaultCheckBoxStyle + AnimatedAcceptVisualSource；TextBox = DefaultTextBoxStyle + DeleteButtonStyle。
use crate::anim::{parse_duration, BrushTrans};
use crate::canvas::Canvas;
use crate::gen::{anim_accept::ACCEPT, tokens};
use crate::geom::*;
use crate::lottie::IconState;
use crate::res::*;
use crate::text::{IconSrc, Shaped};
use crate::ui::*;
use tiny_skia::FillRule;

pub fn weight_of(s: Option<&str>) -> u16 {
    match s { Some("SemiBold") | Some("Semibold") => 600, Some("Bold") => 700, Some("SemiLight") | Some("Semilight") => 350, Some("Light") => 300, _ => 400 }
}
fn ev(cx: &Ctx, st: &'static StyleDef, e: Option<&'static str>) -> Val { match e { Some(e) => cx.res.eval(e, st, &|_| None), None => Val::None } }
fn solid(cx: &Ctx, v: Val) -> u32 { cx.res.v_brush(v).and_then(|b| b.solid()).unwrap_or(0) }
/// SymbolIcon（放在边长 size 的 Viewbox 里）：先按 CSymbolIcon::ConvertSymbolValueToGlyph（icon.cpp:461）换码位；
/// 字号 20 的字形经 Viewbox 等比缩放到 size，等效于按 size 绘制（与导航栏条目图标同一画法）。clip：布局裁剪矩形（DIP）。
pub fn paint_symbol(cv: &mut Canvas, cx: &Ctx, sym: char, x: f32, y: f32, size: f32, argb: u32, clip: Option<Rect>) {
    let g = crate::gen::icons::symbol_glyph(sym);
    match cx.fonts.icon(g, size) {
        Some(IconSrc::Glyph(gs, fi)) => { let (asc, desc, _) = cx.fonts.line_of(fi, size); cx.fonts.draw(cv, &gs, x, lr(y + (size - (asc + desc)) * 0.5, cx.scale) + asc, argb, clip); }
        Some(IconSrc::Vector(vi)) => cx.fonts.draw_vector_icon_clip(cv, vi, x, y, size, argb, clip),
        None => {}
    }
}

// ───────────────────────────── Label（TextBlock 排版样式） ─────────────────────────────
pub struct Label { pub text: String, pub style: &'static StyleDef, pub brush: &'static str, pub rect: Rect, sh: Option<(Shaped, f32, u16)> }
impl Label {
    pub fn new(text: &str, style: &'static StyleDef, brush: &'static str) -> Label { Label { text: text.into(), style, brush, rect: Rect::default(), sh: None } }
    fn font(&self, cx: &Ctx) -> (f32, u16) {
        let fs = cx.res.v_num(ev(cx, self.style, setter(self.style, "FontSize"))).or_else(|| cx.res.num("ControlContentThemeFontSize")).unwrap_or(0.0);
        (fs, weight_of(cx.res.v_str(ev(cx, self.style, setter(self.style, "FontWeight")))))
    }
    pub fn measure(&mut self, cx: &Ctx) -> (f32, f32) {
        let (fs, w) = self.font(cx);
        let sh = cx.fonts.shape(&self.text, fs, w);
        let (_, _, lh) = cx.fonts.line(fs, w);
        let r = (lr_ceil(sh.width, cx.scale), lr_ceil(lh, cx.scale));
        self.sh = Some((sh, fs, w));
        r
    }
    pub fn paint(&mut self, cv: &mut Canvas, cx: &Ctx) {
        if self.sh.is_none() { self.measure(cx); }
        let c = cx.res.brush(self.brush).and_then(|b| b.solid()).unwrap_or(0);
        if let Some((sh, fs, w)) = &self.sh { let (asc, _, _) = cx.fonts.line(*fs, *w); cx.fonts.draw(cv, sh, self.rect.x, self.rect.y + asc, c, None); }
    }
}

// ───────────────────────────── Button ─────────────────────────────
const BS: &StyleDef = &tokens::STYLE_BUTTON_DEFAULT;
pub struct Button {
    pub style: &'static StyleDef, pub text: String, pub enabled: bool, pub rect: Rect, pub over: bool, pub pressed: bool, pub focused: bool, pub kbd: bool, captured: bool, space: bool, bg: BrushTrans, sh: Option<(Shaped, f32, u16)>,
    /// 元素作用域的资源覆盖：(局部资源表, 所属元素名)。例：InfoBar 关闭按钮的 Button.Resources（InfoBar.xaml:128-175）。
    pub lres: Option<(&'static [LocalRes], &'static str)>,
    /// 内容为 Viewbox 包裹的 SymbolIcon：(Symbol 枚举值, Viewbox 边长的资源键)。例：InfoBar 关闭按钮（InfoBar.xaml:176-178）。
    pub symbol: Option<(char, &'static str)>,
}
impl Button {
    pub fn accent(text: &str) -> Button { Button { style: &tokens::STYLE_BUTTON_ACCENT, ..Button::new(text) } }
    pub fn new(text: &str) -> Button { Button { style: BS, text: text.into(), enabled: true, rect: Rect::default(), over: false, pressed: false, focused: false, kbd: false, captured: false, space: false, bg: BrushTrans::default(), sh: None, lres: None, symbol: None } }
    /// ButtonBase ChangeVisualState：Disabled > Pressed > PointerOver > Normal。
    fn state(&self) -> &'static str { if !self.enabled { "Disabled" } else if self.pressed { "Pressed" } else if self.over { "PointerOver" } else { "Normal" } }
    /// 模板来自 BasedOn 链上第一个带模板的样式；属性值（TemplateBinding）仍按本样式的 Setter 链求值。
    fn tpl(&self) -> &'static StyleDef { template_style(self.style) }
    fn ev(&self, cx: &Ctx, e: Option<&'static str>) -> Val {
        let Some(e) = e else { return Val::None };
        match self.lres {
            Some((t, o)) => { let th = cx.res.theme_dict(); cx.res.eval_rl(e, self.style, &|_| None, &|k| local_res(t, o, th, k)) }
            None => cx.res.eval(e, self.style, &|_| None),
        }
    }
    fn p(&self, cx: &Ctx, el: &str, prop: &str) -> Val { self.ev(cx, element_prop(self.tpl(), &[self.state()], el, prop)) }
    fn sp(&self, cx: &Ctx, prop: &str) -> Val { self.ev(cx, setter(self.style, prop)) }
    pub fn measure(&mut self, cx: &Ctx) -> (f32, f32) {
        let s = cx.scale;
        let fs = cx.res.v_num(self.sp(cx, "FontSize")).unwrap_or(0.0);
        let w = weight_of(cx.res.v_str(self.sp(cx, "FontWeight")));
        let pad = cx.res.v_thick(self.sp(cx, "Padding")).unwrap_or([0.0; 4]);
        let bt = lr_thick(cx.res.v_thick(self.sp(cx, "BorderThickness")).unwrap_or([0.0; 4]), s);
        let (cw, ch) = match self.symbol {
            Some((_, key)) => { let v = cx.res.num(key).unwrap_or(0.0); (v, v) }
            None => {
                let sh = cx.fonts.shape(&self.text, fs, w);
                let (_, _, lh) = cx.fonts.line(fs, w);
                let r = (lr_ceil(sh.width, s), lr_ceil(lh, s));
                self.sh = Some((sh, fs, w));
                r
            }
        };
        let mut size = (lr(cw + pad[0] + pad[2] + bt[0] + bt[2], s), lr(ch + pad[1] + pad[3] + bt[1] + bt[3], s));
        // 显式 Width / Height（样式 Setter，如 InfoBarCloseButtonStyle 的 38×38，InfoBar_themeresources.xaml:90-91）
        if let Some(v) = cx.res.v_num(self.sp(cx, "Width")) { size.0 = lr(v, s); }
        if let Some(v) = cx.res.v_num(self.sp(cx, "Height")) { size.1 = lr(v, s); }
        size
    }
    fn update(&mut self, cx: &Ctx) {
        let target = cx.res.v_brush(self.p(cx, "ContentPresenter", "Background"));
        // ContentPresenter.BackgroundTransition = BrushTransition Duration（Button_themeresources.xaml:174）
        let dur = attr(self.tpl(), "ContentPresenter", "BackgroundTransition").and_then(|v| v.split("Duration=").nth(1)).and_then(|d| parse_duration(d.split(';').next().unwrap_or(d))).unwrap_or(0.0);
        self.bg.update(target, dur, cx.now, cx.anim);
    }
    pub fn animating(&self, now: f64) -> bool { self.bg.animating(now) }
    pub fn paint(&mut self, cv: &mut Canvas, cx: &Ctx) {
        self.update(cx);
        let s = cx.scale;
        let bt = lr_thick(cx.res.v_thick(self.p(cx, "ContentPresenter", "BorderThickness")).unwrap_or([0.0; 4]), s);
        let corner = cx.res.v_corner(self.p(cx, "ContentPresenter", "CornerRadius")).unwrap_or([0.0; 4]);
        let outer = cx.res.v_str(self.p(cx, "ContentPresenter", "BackgroundSizing")) == Some("OuterBorderEdge");
        let bg = self.bg.current(cx.now);
        let bb = cx.res.v_brush(self.p(cx, "ContentPresenter", "BorderBrush"));
        paint_border(cv, &BorderSpec { rect: self.rect, thickness: bt, corner, background: bg.as_ref(), border: bb.as_ref(), bg_outer: outer });
        let fg = solid(cx, self.p(cx, "ContentPresenter", "Foreground"));
        let pad = cx.res.v_thick(self.p(cx, "ContentPresenter", "Padding")).unwrap_or([0.0; 4]);
        let inner = self.rect.deflate(bt).deflate(pad);
        if let Some((sym, key)) = self.symbol {
            // Viewbox（HorizontalAlignment/VerticalAlignment = Center）在内容区居中；内容大于布局槽时按槽裁剪
            //（CFrameworkElement::ArrangeCore 的 needsClipBounds，framework.cpp:1905-1913）。
            let v = cx.res.num(key).unwrap_or(0.0);
            let x = lr(inner.x + (inner.w - v) * 0.5, s);
            let y = lr(inner.y + (inner.h - v) * 0.5, s);
            let clip = if v > inner.w || v > inner.h { Some(inner) } else { None };
            paint_symbol(cv, cx, sym, x, y, v, fg, clip);
        } else if let Some((sh, fs, w)) = &self.sh {
            let (asc, _, lh) = cx.fonts.line(*fs, *w);
            let (tw, th) = (lr_ceil(sh.width, s), lr_ceil(lh, s));
            let x = lr(inner.x + (inner.w - tw) * 0.5, s);
            let y = lr(inner.y + (inner.h - th) * 0.5, s);
            cx.fonts.draw(cv, sh, x, y + asc, fg, None);
        }
        if self.focused && self.kbd && cx.res.v_bool(self.sp(cx, "UseSystemFocusVisuals")).unwrap_or(false) {
            let m = cx.res.v_thick(self.sp(cx, "FocusVisualMargin")).unwrap_or([0.0; 4]);
            paint_focus(cv, cx, self.rect, m, corner);
        }
    }
    pub fn input(&mut self, e: &Input) -> bool {
        match e {
            Input::Move(x, y) => { self.over = self.rect.contains(*x, *y); if self.captured { self.pressed = self.over; } false }
            Input::Down(x, y, _) => { if self.enabled && self.rect.contains(*x, *y) { self.captured = true; self.pressed = true; self.over = true; } false }
            Input::Up(x, y) => { let c = self.captured && self.enabled && self.rect.contains(*x, *y); self.captured = false; self.pressed = false; c }
            Input::Leave => { self.over = false; if self.captured { self.pressed = false; } false }
            Input::Key { vk: 0x20, down: true, .. } => { if self.enabled && !self.space { self.space = true; self.pressed = true; } false }
            Input::Key { vk: 0x20, down: false, .. } => { let c = self.space && self.enabled; self.space = false; self.pressed = false; c }
            Input::Key { vk: 0x0D, down: true, .. } => self.enabled,
            Input::Blur => { self.pressed = false; self.space = false; self.captured = false; false }
            _ => false,
        }
    }
}

// ───────────────────────────── CheckBox ─────────────────────────────
const CS: &StyleDef = &tokens::STYLE_CHECKBOX_DEFAULT;
pub struct CheckBox { pub text: String, pub checked: Option<bool>, pub three_state: bool, pub enabled: bool, pub rect: Rect, pub over: bool, pub pressed: bool, pub focused: bool, pub kbd: bool, captured: bool, space: bool, pub icon: IconState, sh: Option<(Shaped, f32)> }
impl CheckBox {
    pub fn new(text: &str, three_state: bool) -> CheckBox {
        CheckBox { text: text.into(), checked: Some(false), three_state, enabled: true, rect: Rect::default(), over: false, pressed: false, focused: false, kbd: false, captured: false, space: false, icon: IconState::new(), sh: None }
    }
    /// CheckBox_Partial.cpp:133-200 —— CombinedStates 名 = {Unchecked|Checked|Indeterminate} + {Disabled > Pressed > PointerOver > Normal}
    fn state(&self) -> String {
        let c = match self.checked { Some(true) => "Checked", Some(false) => "Unchecked", None => "Indeterminate" };
        let p = if !self.enabled { "Disabled" } else if self.pressed { "Pressed" } else if self.over { "PointerOver" } else { "Normal" };
        format!("{c}{p}")
    }
    /// ToggleButton_Partial.cpp:262-297：Checked→(三态?Indeterminate:Unchecked)，Unchecked→Checked，Indeterminate→Unchecked。
    pub fn toggle(&mut self) { self.checked = match self.checked { Some(true) => if self.three_state { None } else { Some(false) }, Some(false) => Some(true), None => Some(false) }; }
    fn p(&self, cx: &Ctx, st: &str, el: &str, prop: &str) -> Val { ev(cx, CS, element_prop(CS, &[st], el, prop)) }
    fn sp(&self, cx: &Ctx, prop: &str) -> Val { ev(cx, CS, setter(CS, prop)) }
    /// 方块尺寸：CheckBox_themeresources.xaml:602 无名 Grid 的 Width/Height = {StaticResource CheckBoxSize}。
    fn box_size(cx: &Ctx) -> f32 { cx.res.num("CheckBoxSize").unwrap_or(0.0) }
    pub fn measure(&mut self, cx: &Ctx) -> (f32, f32) {
        let s = cx.scale;
        let fs = cx.res.v_num(self.sp(cx, "FontSize")).unwrap_or(0.0);
        let pad = cx.res.v_thick(self.sp(cx, "Padding")).unwrap_or([0.0; 4]);
        let min_w = cx.res.v_num(self.sp(cx, "MinWidth")).unwrap_or(0.0);
        let min_h = cx.res.v_num(self.sp(cx, "MinHeight")).unwrap_or(0.0);
        let bx = Self::box_size(cx);
        let sh = cx.fonts.shape(&self.text, fs, 400);
        let (_, _, lh) = cx.fonts.line(fs, 400);
        let w = (bx + pad[0] + lr_ceil(sh.width, s) + pad[2]).max(min_w);
        let h = (pad[1] + lr_ceil(lh, s) + pad[3]).max(bx).max(min_h);
        self.sh = Some((sh, fs));
        (lr(w, s), lr(h, s))
    }
    fn update(&mut self, cx: &Ctx) {
        let st = self.state();
        let target = state_setter(CS, &[st.as_str()], "CheckGlyph.(controls:AnimatedIcon.State)").or_else(|| attr(CS, "CheckGlyph", "controls:AnimatedIcon.State")).unwrap_or("");
        self.icon.set(&ACCEPT, target, cx.now, cx.anim);
    }
    pub fn animating(&self, now: f64) -> bool { self.icon.animating(now) }
    pub fn paint(&mut self, cv: &mut Canvas, cx: &Ctx) {
        self.update(cx);
        let s = cx.scale;
        let st_owned = self.state();
        let st = st_owned.as_str();
        let rb = cx.res.v_brush(self.p(cx, st, "RootGrid", "Background"));
        let rbb = cx.res.v_brush(self.p(cx, st, "RootGrid", "BorderBrush"));
        let rbt = lr_thick(cx.res.v_thick(self.p(cx, st, "RootGrid", "BorderThickness")).unwrap_or([0.0; 4]), s);
        let corner = cx.res.v_corner(self.p(cx, st, "RootGrid", "CornerRadius")).unwrap_or([0.0; 4]);
        paint_border(cv, &BorderSpec { rect: self.rect, thickness: rbt, corner, background: rb.as_ref(), border: rbb.as_ref(), bg_outer: false });
        // 方块所在 Grid：VerticalAlignment=Center（CheckBox_themeresources.xaml:602）
        let bx = Self::box_size(cx);
        let bxr = Rect::new(self.rect.x, lr(self.rect.y + (self.rect.h - bx) * 0.5, s), bx, bx);
        // NormalRectangle：Shape 语义（几何 = 边界内缩 StrokeThickness/2，描边居中）；RadiusX/Y 由 CornerRadius 经转换器绑定；UseLayoutRounding=False
        let fill = cx.res.v_brush(self.p(cx, st, "NormalRectangle", "Fill"));
        let stroke = cx.res.v_brush(self.p(cx, st, "NormalRectangle", "Stroke"));
        let sw = cx.res.v_num(self.p(cx, st, "NormalRectangle", "StrokeThickness")).unwrap_or(0.0);
        let rx = cx.res.v_num(self.p(cx, st, "NormalRectangle", "RadiusX")).unwrap_or(0.0);
        let geo = bxr.deflate([sw * 0.5; 4]);
        if let Some(path) = rounded_corners_path(geo, [rx; 4], None, true) {
            if let Some(f) = &fill { cv.fill_path(&path, f, bxr, FillRule::Winding); }
            if let Some(b) = &stroke { if sw > 0.0 { cv.stroke_path(&path, b, bxr, sw); } }
        }
        // CheckGlyph：AnimatedIcon，Margin 随状态（"0,1,0,-1" / 不确定态 "0"），均匀缩放 = min(w,h)/visualSize（AnimatedIcon.cpp:155-175）
        let m = cx.res.v_thick(ev(cx, CS, state_setter(CS, &[st], "CheckGlyph.Margin").or_else(|| attr(CS, "CheckGlyph", "Margin")))).unwrap_or([0.0; 4]);
        let ir = bxr.deflate(m);
        let gc = solid(cx, self.p(cx, st, "CheckGlyph", "Foreground"));
        let k = (ir.w / ACCEPT.size[0]).min(ir.h / ACCEPT.size[1]);
        let xf = cv.xf().pre_translate(ir.x, ir.y).pre_scale(k, k);
        ACCEPT.render(cv, xf, self.icon.progress(), gc);
        if let Some((sh, fs)) = &self.sh {
            let pad = cx.res.v_thick(self.sp(cx, "Padding")).unwrap_or([0.0; 4]);
            let (asc, _, _) = cx.fonts.line(*fs, 400);
            let fg = solid(cx, self.p(cx, st, "ContentPresenter", "Foreground"));
            cx.fonts.draw(cv, sh, lr(bxr.right() + pad[0], s), lr(self.rect.y + pad[1], s) + asc, fg, None);
        }
        if self.focused && self.kbd && cx.res.v_bool(self.sp(cx, "UseSystemFocusVisuals")).unwrap_or(false) {
            let fm = cx.res.v_thick(self.sp(cx, "FocusVisualMargin")).unwrap_or([0.0; 4]);
            let cr = cx.res.v_corner(self.sp(cx, "CornerRadius")).unwrap_or([0.0; 4]);
            paint_focus(cv, cx, self.rect, fm, cr);
        }
    }
    pub fn input(&mut self, e: &Input) -> bool {
        match e {
            Input::Move(x, y) => { self.over = self.rect.contains(*x, *y); if self.captured { self.pressed = self.over; } false }
            Input::Down(x, y, _) => { if self.enabled && self.rect.contains(*x, *y) { self.captured = true; self.pressed = true; self.over = true; } false }
            Input::Up(x, y) => { let c = self.captured && self.enabled && self.rect.contains(*x, *y); self.captured = false; self.pressed = false; if c { self.toggle(); } c }
            Input::Leave => { self.over = false; if self.captured { self.pressed = false; } false }
            Input::Key { vk: 0x20, down: true, .. } => { if self.enabled && !self.space { self.space = true; self.pressed = true; } false }
            Input::Key { vk: 0x20, down: false, .. } => { let c = self.space && self.enabled; self.space = false; self.pressed = false; if c { self.toggle(); } c }
            Input::Blur => { self.pressed = false; self.space = false; self.captured = false; false }
            _ => false,
        }
    }
}

// ───────────────────────────── TextBox ─────────────────────────────
const TS: &StyleDef = &tokens::STYLE_TEXTBOX_DEFAULT;
const DS: &StyleDef = &tokens::STYLE_TEXTBOX_DELETE_BUTTON;
pub struct TextBox {
    pub text: String, pub placeholder: String, pub header: Option<String>, pub enabled: bool, pub width: f32, pub rect: Rect,
    pub over: bool, pub focused: bool, pub kbd: bool, pub caret: usize, pub anchor: usize, scroll: f32, blink0: f64, drag: bool,
    pub del_over: bool, pub del_pressed: bool, undo: Vec<(String, usize)>, redo: Vec<(String, usize)>,
    /// 输入法组字：(组字串, 每字属性, 组字内光标字符序号)——画在插入点处，带组字下划线（RichEdit / TSF 内联组字）
    pub comp: Option<(String, Vec<u8>, usize)>,
}
struct Lay { boxr: Rect, area: Rect, clip: Rect, del: Option<Rect>, asc: f32, lh: f32, fs: f32, header_y: f32 }
fn caret_x(sh: &Shaped, i: usize) -> f32 { for g in &sh.glyphs { if g.cluster >= i { return g.x; } } sh.width }
fn hit(sh: &Shaped, x: f32, len: usize) -> usize { for g in &sh.glyphs { if x < g.x + g.adv * 0.5 { return g.cluster; } } len }
fn is_word(c: char) -> bool { c.is_alphanumeric() || c == '_' }
fn word_left(t: &str, i: usize) -> usize {
    let v: Vec<(usize, char)> = t[..i].char_indices().collect();
    let mut k = v.len();
    while k > 0 && v[k - 1].1.is_whitespace() { k -= 1; }
    if k > 0 { let w = is_word(v[k - 1].1); while k > 0 && is_word(v[k - 1].1) == w && !v[k - 1].1.is_whitespace() { k -= 1; } }
    if k < v.len() { v[k].0 } else { i }
}
fn word_right(t: &str, i: usize) -> usize {
    let v: Vec<(usize, char)> = t[i..].char_indices().collect();
    let mut k = 0;
    if k < v.len() && !v[k].1.is_whitespace() { let w = is_word(v[k].1); while k < v.len() && is_word(v[k].1) == w && !v[k].1.is_whitespace() { k += 1; } }
    while k < v.len() && v[k].1.is_whitespace() { k += 1; }
    if k < v.len() { i + v[k].0 } else { t.len() }
}
fn word_at(t: &str, i: usize) -> (usize, usize) {
    let v: Vec<(usize, char)> = t.char_indices().collect();
    let k = v.iter().position(|(j, _)| *j >= i).unwrap_or(v.len());
    if k >= v.len() { return (t.len(), t.len()); }
    let w = is_word(v[k].1);
    let (mut a, mut b) = (k, k);
    while a > 0 && is_word(v[a - 1].1) == w { a -= 1; }
    while b < v.len() && is_word(v[b].1) == w { b += 1; }
    (v[a].0, if b < v.len() { v[b].0 } else { t.len() })
}
impl TextBox {
    pub fn new(placeholder: &str, header: Option<&str>, text: &str, width: f32) -> TextBox {
        TextBox { text: text.into(), placeholder: placeholder.into(), header: header.map(|h| h.into()), enabled: true, width, rect: Rect::default(),
            over: false, focused: false, kbd: false, caret: text.len(), anchor: text.len(), scroll: 0.0, blink0: 0.0, drag: false, del_over: false, del_pressed: false, undo: Vec::new(), redo: Vec::new(), comp: None }
    }
    /// CommonStates：Disabled > Focused > PointerOver > Normal（无 Pressed 状态，TextBox_themeresources.xaml:254-310）。
    fn state(&self) -> &'static str { if !self.enabled { "Disabled" } else if self.focused { "Focused" } else if self.over { "PointerOver" } else { "Normal" } }
    fn p(&self, cx: &Ctx, el: &str, prop: &str) -> Val { ev(cx, TS, element_prop(TS, &[self.state()], el, prop)) }
    fn sp(&self, cx: &Ctx, prop: &str) -> Val { ev(cx, TS, setter(TS, prop)) }
    fn lay(&self, cx: &Ctx) -> Lay {
        let s = cx.scale;
        let fs = cx.res.v_num(self.sp(cx, "FontSize")).unwrap_or(0.0);
        let (asc, _, lh0) = cx.fonts.line(fs, 400);
        let lh = lr_ceil(lh0, s);
        let mut y = self.rect.y;
        let mut header_y = y;
        if self.header.is_some() {
            let m = cx.res.v_thick(self.p(cx, "HeaderContentPresenter", "Margin")).unwrap_or([0.0; 4]);
            header_y = y + m[1];
            y = lr(y + m[1] + lh + m[3], s);
        }
        let bt = lr_thick(cx.res.v_thick(self.sp(cx, "BorderThickness")).unwrap_or([0.0; 4]), s);
        let pad = cx.res.v_thick(self.sp(cx, "Padding")).unwrap_or([0.0; 4]);
        let min_h = cx.res.v_num(self.sp(cx, "MinHeight")).unwrap_or(0.0);
        let bh = lr((bt[1] + pad[1] + lh + pad[3] + bt[3]).max(min_h), s);
        let boxr = Rect::new(self.rect.x, y, self.rect.w, bh);
        let dw = attr(TS, "DeleteButton", "Width").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        // CanInvokeDeleteButton（TextBox.cpp:852-862）+ 宽度 > 5em（TextBox.cpp:286-298）
        let show = self.enabled && self.focused && !self.text.is_empty() && self.rect.w > fs * 5.0;
        let col0 = Rect::new(boxr.x, boxr.y, if show { boxr.w - dw } else { boxr.w }, bh);
        let clip = col0.deflate(bt);
        let area = clip.deflate(pad);
        Lay { boxr, area, clip, del: if show { Some(Rect::new(boxr.right() - dw, boxr.y, dw, bh)) } else { None }, asc, lh, fs, header_y }
    }
    pub fn measure(&mut self, cx: &Ctx) -> (f32, f32) {
        let minw = cx.res.v_num(self.sp(cx, "MinWidth")).unwrap_or(0.0);
        self.rect.w = lr(self.width.max(minw), cx.scale);
        let l = self.lay(cx);
        (self.rect.w, l.boxr.bottom() - self.rect.y)
    }
    fn blink_on(&self, cx: &Ctx) -> bool {
        if cx.blink_ms == 0 || cx.blink_ms == u32::MAX { return true; }
        (((cx.now - self.blink0).max(0.0) * 1000.0 / cx.blink_ms as f64) as u64) % 2 == 0
    }
    pub fn paint(&mut self, cv: &mut Canvas, cx: &Ctx) {
        let s = cx.scale;
        let l = self.lay(cx);
        if let Some(h) = &self.header {
            let c = solid(cx, self.p(cx, "HeaderContentPresenter", "Foreground"));
            let sh = cx.fonts.shape(h, l.fs, 400);
            cx.fonts.draw(cv, &sh, self.rect.x, l.header_y + l.asc, c, None);
        }
        let bg = cx.res.v_brush(self.p(cx, "BorderElement", "Background"));
        let bb = cx.res.v_brush(self.p(cx, "BorderElement", "BorderBrush"));
        let bt = lr_thick(cx.res.v_thick(self.p(cx, "BorderElement", "BorderThickness")).unwrap_or([0.0; 4]), s);
        let cr = cx.res.v_corner(self.p(cx, "BorderElement", "CornerRadius")).unwrap_or([0.0; 4]);
        paint_border(cv, &BorderSpec { rect: l.boxr, thickness: bt, corner: cr, background: bg.as_ref(), border: bb.as_ref(), bg_outer: false });
        let fg = solid(cx, self.p(cx, "ContentElement", "Foreground"));
        // 组字期间显示的文字 = 正文在插入点处插入组字串；插入点移到组字串内的光标处
        let (dtext, dcaret, comp) = self.display();
        let sh = cx.fonts.shape(&dtext, l.fs, 400);
        let cxp = caret_x(&sh, dcaret);
        if cxp - self.scroll > l.area.w { self.scroll = cxp - l.area.w; }
        if cxp - self.scroll < 0.0 { self.scroll = cxp; }
        if sh.width - self.scroll < l.area.w { self.scroll = (sh.width - l.area.w).max(0.0).min(self.scroll); }
        let tx = l.area.x - self.scroll;
        let base = l.area.y + l.asc;
        // 文字在 ContentElement（ScrollViewer）的 ScrollContentPresenter 视口内显示，视口在 Padding 之内：横向滚动时左右仍留出内边距
        let view = Rect::new(l.area.x, l.clip.y, l.area.w, l.clip.h);
        let clip = if sh.width > l.area.w || self.scroll > 0.0 { Some(view) } else { None };
        if dtext.is_empty() {
            let pc = solid(cx, self.p(cx, "PlaceholderTextContentPresenter", "Foreground"));
            let ps = cx.fonts.shape(&self.placeholder, l.fs, 400);
            cx.fonts.draw(cv, &ps, l.area.x, base, pc, None);
        } else {
            let (a, b) = (self.caret.min(self.anchor), self.caret.max(self.anchor));
            if self.focused && a != b && comp.is_none() {
                let hc = solid(cx, self.sp(cx, "SelectionHighlightColor"));
                let (x0, x1) = ((tx + caret_x(&sh, a)).max(view.x), (tx + caret_x(&sh, b)).min(view.right()));
                if x1 > x0 { cv.fill_rect(Rect::new(x0, l.area.y, x1 - x0, l.lh), hc); }
            }
            // 选中文字前景：TextOnAccentFillColorSelectedTextBrush（Common_themeresources_any.xaml；D2DTextDrawingContext.cpp:195 选中字形用高亮前景画刷单独绘制）
            let sel_fg = cx.res.brush("TextOnAccentFillColorSelectedTextBrush").and_then(|b| b.solid()).unwrap_or(fg);
            let sel = if self.focused && comp.is_none() { (a, b) } else { (0, 0) };
            cx.fonts.draw_sel(cv, &sh, tx, base, fg, sel_fg, sel, clip);
            // 组字下划线：IMM32 组字属性 ATTR_INPUT(0) / ATTR_TARGET_NOTCONVERTED(3) 虚线，ATTR_CONVERTED(2) / ATTR_TARGET_CONVERTED(1) 实线，目标段(1/3)加粗
            if let (Some((c0, _)), Some((cs, attrs, _))) = (comp, self.comp.as_ref()) {
                let px = 1.0 / s;
                let uy = (((base + ((l.lh - l.asc) * 0.3).max(1.0)) * s).round()) / s;
                let mut off = c0;
                for (k, ch) in cs.chars().enumerate() {
                    let a = attrs.get(k).copied().unwrap_or(0);
                    let (x0, x1) = ((tx + caret_x(&sh, off)).max(view.x), (tx + caret_x(&sh, off + ch.len_utf8())).min(view.right()));
                    off += ch.len_utf8();
                    if x1 <= x0 { continue; }
                    let th = if a == 1 || a == 3 { 2.0 * px } else { px };
                    if a == 1 || a == 2 { cv.fill_rect(Rect::new(x0, uy, x1 - x0, th), fg); }
                    else {
                        // 虚线：划与空各约 1 DIP（取整到物理像素）
                        let dash = s.round().max(1.0) / s;
                        let mut x = ((x0 * s).round() / s).max(x0);
                        while x < x1 { cv.fill_rect(Rect::new(x, uy, dash.min(x1 - x), th), fg); x += dash * 2.0; }
                    }
                }
            }
        }
        // 有选区时不显示插入点（Windows 编辑控件 / RichEdit 行为）
        if self.focused && (self.caret == self.anchor || comp.is_some()) && self.blink_on(cx) {
            let x = ((tx + cxp) * s).round() / s;
            cv.fill_rect(Rect::new(x, l.area.y, 1.0 / s, l.lh), fg);
        }
        if let Some(dr) = l.del { self.paint_delete(cv, cx, dr); }
    }
    fn del_state(&self) -> &'static str { if !self.enabled { "Disabled" } else if self.del_pressed { "Pressed" } else if self.del_over { "PointerOver" } else { "Normal" } }
    fn paint_delete(&self, cv: &mut Canvas, cx: &Ctx, dr: Rect) {
        let s = cx.scale;
        let ds = [self.del_state()];
        let dp = |el: &str, prop: &str| ev(cx, DS, element_prop(DS, &ds, el, prop));
        // ButtonLayoutGrid：Margin = TextBoxInnerButtonMargin；BorderThickness/CornerRadius 经 DeleteButton 的 TemplateBinding 取自 TextBox
        let m = cx.res.v_thick(dp("ButtonLayoutGrid", "Margin")).unwrap_or([0.0; 4]);
        let inner = dr.deflate(m);
        let bt = lr_thick(cx.res.v_thick(self.sp(cx, "BorderThickness")).unwrap_or([0.0; 4]), s);
        let cr = cx.res.v_corner(self.sp(cx, "CornerRadius")).unwrap_or([0.0; 4]);
        let bg = cx.res.v_brush(dp("ButtonLayoutGrid", "Background"));
        let bb = cx.res.v_brush(dp("ButtonLayoutGrid", "BorderBrush"));
        paint_border(cv, &BorderSpec { rect: inner, thickness: bt, corner: cr, background: bg.as_ref(), border: bb.as_ref(), bg_outer: false });
        let size = cx.res.v_num(dp("GlyphElement", "FontSize")).unwrap_or(0.0);
        let gc = solid(cx, dp("GlyphElement", "Foreground"));
        let Some(g) = cx.res.v_str(dp("GlyphElement", "Text")).and_then(|t| t.chars().next()) else { return };
        match cx.fonts.icon(g, size) {
            Some(IconSrc::Glyph(sh, fi)) => {
                let (asc, desc, _) = cx.fonts.line_of(fi, size);
                let x = inner.x + (inner.w - sh.width) * 0.5;
                let y = inner.y + (inner.h - (asc + desc)) * 0.5;
                cx.fonts.draw(cv, &sh, lr(x, s), lr(y, s) + asc, gc, None);
            }
            Some(IconSrc::Vector(ic)) => {
                let x = lr(inner.x + (inner.w - size) * 0.5, s);
                let y = lr(inner.y + (inner.h - size) * 0.5, s);
                cx.fonts.draw_vector_icon(cv, ic, x, y, size, gc);
            }
            None => {}
        }
    }
    /// 组字期间显示的文字、显示文字中的插入点、组字区间（字节）
    fn display(&self) -> (String, usize, Option<(usize, usize)>) {
        match &self.comp {
            Some((c, _, cur)) if !c.is_empty() => {
                let mut d = String::with_capacity(self.text.len() + c.len());
                d.push_str(&self.text[..self.caret]); d.push_str(c); d.push_str(&self.text[self.caret..]);
                let cb = c.char_indices().nth(*cur).map(|(i, _)| i).unwrap_or(c.len());
                (d, self.caret + cb, Some((self.caret, self.caret + c.len())))
            }
            _ => (self.text.clone(), self.caret, None),
        }
    }
    pub fn caret_rect(&self, cx: &Ctx) -> Rect {
        let l = self.lay(cx);
        let (dtext, dcaret, _) = self.display();
        let sh = cx.fonts.shape(&dtext, l.fs, 400);
        Rect::new(l.area.x - self.scroll + caret_x(&sh, dcaret), l.area.y, 1.0, l.lh)
    }
    pub fn ibeam(&self, cx: &Ctx, x: f32, y: f32) -> bool {
        if !self.enabled { return false; }
        let l = self.lay(cx);
        if !l.boxr.contains(x, y) || l.del.map(|d| d.contains(x, y)).unwrap_or(false) { return false; }
        // 悬停在已选中的文字上时用箭头（RichEdit 选区拖放语义）
        let (a, b) = (self.caret.min(self.anchor), self.caret.max(self.anchor));
        if self.focused && a != b {
            let sh = cx.fonts.shape(&self.text, l.fs, 400);
            let tx = l.area.x - self.scroll;
            let (x0, x1) = (tx + caret_x(&sh, a), tx + caret_x(&sh, b));
            if x >= x0 && x < x1 && y >= l.area.y && y < l.area.y + l.lh { return false; }
        }
        true
    }
    pub fn set_focus(&mut self, f: bool, kbd: bool, now: f64) { self.focused = f; self.kbd = kbd; self.blink0 = now; if !f { self.drag = false; } }
    fn push_undo(&mut self) { self.undo.push((self.text.clone(), self.caret)); if self.undo.len() > 100 { self.undo.remove(0); } self.redo.clear(); }
    pub fn can_undo(&self) -> bool { !self.undo.is_empty() }
    pub fn can_redo(&self) -> bool { !self.redo.is_empty() }
    pub fn sel_len(&self) -> usize { self.caret.max(self.anchor) - self.caret.min(self.anchor) }
    fn redo_once(&mut self) { if let Some((t, c)) = self.redo.pop() { self.undo.push((self.text.clone(), self.caret)); self.text = t; self.caret = c.min(self.text.len()); self.anchor = self.caret; } }
    /// 右键菜单命令（与 Ctrl+X/C/V/Z/Y/A 同一实现）。
    pub fn exec(&mut self, cmd: crate::menu::Cmd, host: &Host) {
        use crate::menu::Cmd;
        match cmd { Cmd::Cut => { self.key(0x58, false, true, host); } Cmd::Copy => { self.key(0x43, false, true, host); } Cmd::Paste => { self.key(0x56, false, true, host); }
                    Cmd::Undo => { self.key(0x5A, false, true, host); } Cmd::Redo => self.redo_once(), Cmd::SelectAll => { self.key(0x41, false, true, host); } }
    }
    /// 右键：点在选区外则把插入点移到点击处，点在选区内保留选区。
    pub fn context_click(&mut self, cx: &Ctx, x: f32) {
        let l = self.lay(cx);
        let sh = cx.fonts.shape(&self.text, l.fs, 400);
        let i = hit(&sh, x - (l.area.x - self.scroll), self.text.len());
        let (a, b) = self.sel();
        if !(a != b && i >= a && i <= b) { self.caret = i; self.anchor = i; }
    }
    fn sel(&self) -> (usize, usize) { (self.caret.min(self.anchor), self.caret.max(self.anchor)) }
    fn insert(&mut self, t: &str) {
        let t: String = t.chars().filter(|c| !c.is_control()).collect();
        if t.is_empty() { return; }
        self.push_undo();
        let (a, b) = self.sel();
        self.text.replace_range(a..b, &t);
        self.caret = a + t.len();
        self.anchor = self.caret;
    }
    /// 光标按簇移动：emoji 序列、组合附加符号不会被拆开（text.rs next_cluster / prev_cluster）
    fn prev(&self, i: usize) -> usize { crate::text::prev_cluster(&self.text, i) }
    fn next(&self, i: usize) -> usize { crate::text::next_cluster(&self.text, i) }
    fn mv(&mut self, to: usize, shift: bool) { self.caret = to; if !shift { self.anchor = to; } }
    fn key(&mut self, vk: u32, shift: bool, ctrl: bool, host: &Host) -> bool {
        let len = self.text.len();
        match vk {
            0x25 => { let t = if !shift && self.caret != self.anchor { self.sel().0 } else if ctrl { word_left(&self.text, self.caret) } else { self.prev(self.caret) }; self.mv(t, shift); false }
            0x27 => { let t = if !shift && self.caret != self.anchor { self.sel().1 } else if ctrl { word_right(&self.text, self.caret) } else { self.next(self.caret) }; self.mv(t, shift); false }
            0x24 => { self.mv(0, shift); false }
            0x23 => { self.mv(len, shift); false }
            0x08 => {
                let (a, b) = self.sel();
                if a != b { self.push_undo(); self.text.replace_range(a..b, ""); self.caret = a; }
                else if a > 0 { self.push_undo(); let p = if ctrl { word_left(&self.text, a) } else { self.prev(a) }; self.text.replace_range(p..a, ""); self.caret = p; }
                self.anchor = self.caret; true
            }
            0x2E => {
                let (a, b) = self.sel();
                if a != b { self.push_undo(); self.text.replace_range(a..b, ""); self.caret = a; }
                else if a < len { self.push_undo(); let n = if ctrl { word_right(&self.text, a) } else { self.next(a) }; self.text.replace_range(a..n, ""); }
                self.anchor = self.caret; true
            }
            0x41 if ctrl => { self.anchor = 0; self.caret = len; false }
            0x43 if ctrl => { let (a, b) = self.sel(); if a != b { (host.clip_set)(&self.text[a..b]); } false }
            0x58 if ctrl => { let (a, b) = self.sel(); if a != b { (host.clip_set)(&self.text[a..b]); self.push_undo(); self.text.replace_range(a..b, ""); self.caret = a; self.anchor = a; } true }
            0x56 if ctrl => { if let Some(t) = (host.clip_get)() { let t: String = t.chars().filter(|c| *c != '\r' && *c != '\n').collect(); self.insert(&t); } true }
            0x5A if ctrl => { if let Some((t, c)) = self.undo.pop() { self.redo.push((self.text.clone(), self.caret)); self.text = t; self.caret = c.min(self.text.len()); self.anchor = self.caret; } true }
            0x59 if ctrl => { self.redo_once(); true }
            _ => false,
        }
    }
    pub fn input(&mut self, e: &Input, cx: &Ctx, host: &Host) -> bool {
        if !self.enabled { if let Input::Move(x, y) = e { self.over = self.rect.contains(*x, *y); } return false; }
        let l = self.lay(cx);
        match e {
            Input::Move(x, y) => {
                self.over = self.rect.contains(*x, *y);
                self.del_over = l.del.map(|d| d.contains(*x, *y)).unwrap_or(false);
                if self.drag { let sh = cx.fonts.shape(&self.text, l.fs, 400); self.caret = hit(&sh, *x - (l.area.x - self.scroll), self.text.len()); self.blink0 = cx.now; }
                false
            }
            Input::Down(x, y, clicks) => {
                if let Some(d) = l.del { if d.contains(*x, *y) { self.del_pressed = true; return false; } }
                if !l.boxr.contains(*x, *y) { return false; }
                let sh = cx.fonts.shape(&self.text, l.fs, 400);
                let i = hit(&sh, *x - (l.area.x - self.scroll), self.text.len());
                if *clicks >= 2 { let (a, b) = word_at(&self.text, i); self.anchor = a; self.caret = b; } else { self.caret = i; self.anchor = i; self.drag = true; }
                self.blink0 = cx.now;
                false
            }
            Input::Up(x, y) => {
                self.drag = false;
                if self.del_pressed {
                    self.del_pressed = false;
                    if l.del.map(|d| d.contains(*x, *y)).unwrap_or(false) { self.push_undo(); self.text.clear(); self.caret = 0; self.anchor = 0; return true; }
                }
                false
            }
            Input::Leave => { self.over = false; self.del_over = false; false }
            Input::Blur => { self.drag = false; self.del_pressed = false; false }
            Input::Char(c) => { self.insert(&c.to_string()); self.blink0 = cx.now; true }
            Input::Ime(t) => { self.comp = None; self.insert(t); self.blink0 = cx.now; true }
            Input::ImeComp(t, attrs, cur) => {
                // 组字开始时若有选区，先删掉（RichEdit 行为：组字结果替换选中文字）
                if self.comp.is_none() && !t.is_empty() { let (a, b) = self.sel(); if a != b { self.push_undo(); self.text.replace_range(a..b, ""); self.caret = a; self.anchor = a; } }
                self.comp = if t.is_empty() { None } else { Some((t.clone(), attrs.clone(), *cur)) };
                self.blink0 = cx.now;
                true
            }
            Input::Key { vk, down: true, shift, ctrl } => { let r = self.key(*vk, *shift, *ctrl, host); self.blink0 = cx.now; r }
            _ => false,
        }
    }
}

// ───────────────────────────── 视觉指纹（局部重绘） ─────────────────────────────
use crate::vis::V;
impl Label { pub fn vis(&self, v: &mut V) { v.s(&self.text).r(self.rect); } }
impl Button {
    pub fn vis(&self, v: &mut V, now: f64) {
        v.s(&self.text).r(self.rect).b(self.enabled).b(self.over).b(self.pressed).b(self.focused).b(self.kbd).anim(self.animating(now), now);
    }
}
impl CheckBox {
    pub fn vis(&self, v: &mut V, now: f64) {
        v.s(&self.text).r(self.rect).b(self.enabled).b(self.over).b(self.pressed).b(self.focused).b(self.kbd)
            .u(match self.checked { Some(true) => 1, Some(false) => 0, None => 2 }).anim(self.animating(now), now);
    }
}
impl TextBox {
    /// 光标闪烁相位也写进指纹：闪烁时只重绘这个文本框
    pub fn vis(&self, v: &mut V, cx: &Ctx) {
        v.s(&self.text).s(&self.placeholder).r(self.rect).b(self.enabled).b(self.over).b(self.focused).b(self.kbd)
            .u(self.caret as u64).u(self.anchor as u64).f(self.scroll).b(self.del_over).b(self.del_pressed).b(self.focused && self.blink_on(cx));
        if let Some((c, a, k)) = &self.comp { v.s(c).u(*k as u64); for x in a { v.u(*x as u64); } }
    }
}
