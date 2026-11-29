//! NavigationView（PaneDisplayMode=Auto，左侧窗格）—— controls/dev/NavigationView（NavigationView.xaml / NavigationView_themeresources.xaml /
//! NavigationView.cpp）+ controls/dev/SplitView（SplitView_themeresources.xaml）+ NavigationBackButton.xaml。
//! 样式数值全部经 gen::tokens 取自 microsoft-ui-xaml@1ca29b7；C++ 中的常量与布局逻辑在此逐条注明 file:line。
//! 显示模式（NavigationView.cpp:1624-1703、:3077-3104）：宽 ≥ ExpandedModeThresholdWidth → Expanded（SplitView CompactInline）；
//! 宽 < CompactModeThresholdWidth → Minimal（Overlay）；其余 Compact（CompactOverlay）。
use crate::anim::{bezier_ease, parse_duration};
use crate::canvas::Canvas;
use crate::controls::weight_of;
use crate::geom::*;
use crate::gen::anim_back::BACK;
use crate::gen::anim_globalnav::GLOBAL_NAV;
use crate::gen::anim_settings::SETTINGS;
use crate::gen::tokens;
use crate::lottie::{AnimatedVisual, IconState};
use crate::res::*;
use crate::text::{IconSrc, Shaped};
use crate::ui::*;

const NV: &StyleDef = &tokens::STYLE_NAVVIEW;
const NVI: &StyleDef = &tokens::STYLE_NAVVIEW_ITEM;
const PR: &StyleDef = &tokens::STYLE_NAV_ITEM_PRESENTER_LEFT;
const TG: &StyleDef = &tokens::STYLE_NAV_PANE_TOGGLE;
const BK: &StyleDef = &tokens::STYLE_NAV_BACK_BUTTON;
const HD: &StyleDef = &tokens::STYLE_NAV_HEADER;

/// NavigationView.cpp:90-91 c_backButtonHeight / c_backButtonWidth
const C_BACK_BUTTON_HEIGHT: f32 = 40.0;
const C_BACK_BUTTON_WIDTH: f32 = 40.0;
/// 阈值默认值：controls/dev/Generated/NavigationView.properties.cpp:101（641）/ :145（1008）
pub const COMPACT_MODE_THRESHOLD: f32 = 641.0;
pub const EXPANDED_MODE_THRESHOLD: f32 = 1008.0;
/// OpenPaneLength 默认值：NavigationView.properties.cpp:343；TemplateSettings.OpenPaneLength = max(0, min(宽, OpenPaneLength))（NavigationView.cpp:1604-1613）
pub const OPEN_PANE_LENGTH: f32 = 320.0;
/// 浮层窗格动画（SplitView_themeresources.xaml:55-79 / 111-140 打开 0:0:0.35；177-199 / 229-258 关闭 0:0:0.12；KeySpline 0.1,0.9 0.2,1.0）
const OVERLAY_OPEN: f64 = 0.35;
const OVERLAY_CLOSE: f64 = 0.12;
const OVERLAY_SPLINE: [f32; 4] = [0.1, 0.9, 0.2, 1.0];
/// 内联窗格动画 KeySpline（SplitView_themeresources.xaml:355-405：0.0,0.35 0.15,1.0）
const INLINE_SPLINE: [f32; 4] = [0.0, 0.35, 0.15, 1.0];
/// 选中指示条动画（NavigationView.cpp:2218-2221 缓动点，2410-2460 PlayIndicatorAnimations：600ms、第 0.333 处单步、CenterPoint 200ms）
const IND_DURATION: f64 = 0.6;
const IND_CENTER_DURATION: f64 = 0.2;
const IND_STEP: f32 = 0.333;
const IND_FRAME1: [f32; 4] = [0.9, 0.1, 1.0, 0.2];
const IND_FRAME2: [f32; 4] = [0.1, 0.9, 0.2, 1.0];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode { Minimal, Compact, Expanded }

pub struct NavItem {
    pub label: String, pub glyph: Option<char>, pub anim_icon: Option<&'static AnimatedVisual>, pub enabled: bool,
    pub over: bool, pub pressed: bool, icon: IconState, sh: Option<Shaped>, rect: Rect,
}
impl NavItem {
    pub fn new(label: &str, glyph: Option<char>) -> NavItem {
        NavItem { label: label.into(), glyph, anim_icon: None, enabled: true, over: false, pressed: false, icon: IconState::new(), sh: None, rect: Rect::default() }
    }
    /// 设置项：AnimatedIcon(AnimatedSettingsVisualSource)，文字 SR_SettingsButtonName（NavigationView.cpp:1431-1447；Strings/en-us/Resources.resw:132-133）
    pub fn settings() -> NavItem { NavItem { anim_icon: Some(&SETTINGS), ..NavItem::new("Settings", None) } }
}

#[derive(Default)]
struct Btn { over: bool, pressed: bool, key: bool, icon: IconState, rect: Rect }

/// 键盘焦点所在的 NavigationView 部件
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NavFocus { Toggle, Item(usize) }

struct PaneAnim { opening: bool, t0: f64 }
struct IndAnim { prev: usize, next: usize, t0: f64 }

/// 某一时刻窗格与内容的几何（SplitView 状态 + 过渡动画求值）
#[derive(Clone, Copy, Debug)]
pub struct PaneVis { pub col: f32, pub clip: f32, pub pane_dx: f32, pub content_dx: f32, pub list_full: bool, pub overlay: bool, pub visible: bool }

pub struct NavView {
    pub items: Vec<NavItem>, pub footer: Vec<NavItem>, pub selected: usize, pub header: String,
    /// 菜单项 / 页脚项各自所在 ScrollViewer 的视口（MenuItemsScrollViewer / FooterItemsScrollViewer，NavigationView.xaml:363、380）
    menu_view: Rect, footer_view: Rect,
    /// 窗格离屏层（跨帧复用，按打开宽度 × 窗口高度分配）
    layer: Option<Canvas>, layer_key: Option<u64>,
    pub open: bool, force_closed: bool, pub mode: Mode, mode_set: bool, pane: Option<PaneAnim>, ind: Option<IndAnim>,
    toggle: Btn, back: Btn, pub back_enabled: bool, pub focus: Option<NavFocus>, pub kbd: bool, pub size: (f32, f32), hsh: Option<Shaped>, hsh_text: String,
}

fn ev(cx: &Ctx, st: &'static StyleDef, e: Option<&'static str>) -> Val { match e { Some(e) => cx.res.eval(e, st, &|_| None), None => Val::None } }
fn res_num(cx: &Ctx, k: &str) -> f32 { cx.res.num(k).unwrap_or(0.0) }
fn res_thick(cx: &Ctx, k: &str) -> [f32; 4] { cx.res.get(k).and_then(|r| cx.res.v_thick(Val::R(r))).unwrap_or([0.0; 4]) }
fn res_corner(cx: &Ctx, k: &str) -> [f32; 4] { cx.res.get(k).and_then(|r| cx.res.v_corner(Val::R(r))).unwrap_or([0.0; 4]) }
fn res_dur(cx: &Ctx, k: &str) -> f64 { match cx.res.get(k) { Some(R::Str(s)) => parse_duration(s).unwrap_or(0.0), _ => 0.0 } }
/// 画刷资源；AcrylicBrush 暂用其 FallbackColor（应用内亚克力的模糊/噪点未实现，见剩余差异）
fn res_brush(cx: &Ctx, k: &str) -> Option<Brush> {
    match cx.res.get(k)? { R::Acrylic(a) => Some(Brush::Solid(cx.res.color(a.fallback))), r => cx.res.brush_of(r) }
}
/// 视觉状态 Setter / 动画终值 > 模板属性
fn st_val(cx: &Ctx, st: &'static StyleDef, states: &[&str], el: &str, prop: &str) -> Val {
    let key = format!("{el}.{prop}");
    if let Some(v) = state_setter(st, states, &key) { return ev(cx, st, Some(v)); }
    ev(cx, st, element_prop(st, states, el, prop))
}
fn icon_state(st: &'static StyleDef, states: &[&str], el: &str) -> &'static str {
    state_setter(st, states, &format!("{el}.(controls:AnimatedIcon.State)"))
        .or_else(|| st.named.iter().find(|n| n.name == el).and_then(|n| n.attrs.iter().find(|(k, _)| k.ends_with("AnimatedIcon.State")).map(|(_, v)| *v)))
        .unwrap_or("Normal")
}
fn solid(b: Option<Brush>) -> u32 { b.and_then(|b| b.solid()).unwrap_or(0) }

impl NavView {
    pub fn new(items: Vec<NavItem>, footer: Vec<NavItem>) -> NavView {
        NavView { items, footer, menu_view: Rect::default(), footer_view: Rect::default(), layer: None, layer_key: None, selected: 0, header: String::new(), open: true, force_closed: false, mode: Mode::Expanded, mode_set: false, pane: None, ind: None,
            toggle: Btn::default(), back: Btn::default(), back_enabled: false, focus: None, kbd: false, size: (0.0, 0.0), hsh: None, hsh_text: String::new() }
    }
    pub fn count(&self) -> usize { self.items.len() + self.footer.len() }
    fn item(&self, i: usize) -> &NavItem { if i < self.items.len() { &self.items[i] } else { &self.footer[i - self.items.len()] } }
    fn item_mut(&mut self, i: usize) -> &mut NavItem { let n = self.items.len(); if i < n { &mut self.items[i] } else { &mut self.footer[i - n] } }
    fn compact_len(&self, cx: &Ctx) -> f32 { cx.res.v_num(ev(cx, NV, setter(NV, "CompactPaneLength"))).unwrap_or(0.0) }
    fn open_len(&self) -> f32 { OPEN_PANE_LENGTH.min(self.size.0).max(0.0) }
    /// IsBackButtonVisible=Auto（NavigationView.idl:244）且非 Xbox → 显示（NavigationView.cpp:2119-2123）；Minimal 且窗格打开时不显示（:2085-2088）
    fn show_back(&self) -> bool { !(self.mode == Mode::Minimal && self.open) }
    /// 关闭按钮：窗格打开、PaneDisplayMode=Auto 且 DisplayMode=Minimal（NavigationView.cpp:2096-2117）
    fn show_close(&self) -> bool { self.open && self.mode == Mode::Minimal }

    /// UpdateAdaptiveLayout（NavigationView.cpp:1624-1703）+ 按钮事件规则（:1872-1885、:5293-5299）
    pub fn set_width(&mut self, w: f32) {
        let m = if w >= EXPANDED_MODE_THRESHOLD { Mode::Expanded } else if w > 0.0 && w < COMPACT_MODE_THRESHOLD { Mode::Minimal } else { Mode::Compact };
        if !self.mode_set {
            self.mode_set = true;
            self.mode = m;
            self.open = m == Mode::Expanded; // 初始非强制更新：Minimal/Compact 关闭窗格（:1673-1678），Expanded 打开（:1684-1690）
            return;
        }
        if m == self.mode { return; }
        let prev = self.mode;
        self.mode = m;
        self.pane = None; // 显示模式切换按无过渡处理（UpdateVisualStateForDisplayModeGroup useTransitions=false，:3077-3130）
        if m == Mode::Expanded && !self.force_closed { self.open = true; }
        if (prev == Mode::Expanded && m == Mode::Compact) || m == Mode::Minimal { self.open = false; }
    }
    fn set_open(&mut self, v: bool, now: f64, anim: bool) {
        if self.open == v { return; }
        self.open = v;
        self.pane = if anim { Some(PaneAnim { opening: v, t0: now }) } else { None };
    }
    pub fn toggle_pane(&mut self, now: f64, anim: bool) {
        // OnPaneToggleButtonClick（NavigationView.cpp:1872-1885）
        if self.open { self.force_closed = true; self.set_open(false, now, anim); } else { self.force_closed = false; self.set_open(true, now, anim); }
    }
    /// 窗格几何求值（SplitView 视觉状态与过渡）
    pub fn pane_vis(&self, cx: &Ctx) -> PaneVis {
        let (c, o) = (self.compact_len(cx), self.open_len());
        let d = (o - c).max(0.0);
        let t = |a: &PaneAnim| (cx.now - a.t0) as f32;
        let active = |a: &PaneAnim, dur: f64| cx.anim && (cx.now - a.t0) < dur;
        match self.mode {
            Mode::Expanded => {
                let (pre, full) = (res_dur(cx, "SplitViewPaneAnimationOpenPreDuration"), res_dur(cx, "SplitViewPaneAnimationOpenDuration"));
                let e = |a: &PaneAnim, dur: f64| if dur <= 0.0 { 1.0 } else { bezier_ease(INLINE_SPLINE, (t(a) / dur as f32).clamp(0.0, 1.0)) };
                match &self.pane {
                    // ClosedCompactLeft→OpenInlineLeft（SplitView_themeresources.xaml:355-381）：栏宽立即为 OpenPaneLength；内容 −Δ→0（OpenPreDuration），窗格裁剪 −Δ→0（OpenDuration）
                    Some(a) if a.opening && active(a, full) => PaneVis { col: o, clip: o - d * (1.0 - e(a, full)), pane_dx: 0.0, content_dx: -d * (1.0 - e(a, pre)), list_full: true, overlay: false, visible: true },
                    // OpenInlineLeft→ClosedCompactLeft（:382-405）：栏宽立即为 CompactPaneLength；内容 +Δ→0；裁剪 0→−Δ；ListSizeCompact 在 PaneClosing 时生效（NavigationView.cpp:1977-1986）
                    Some(a) if !a.opening && active(a, full) => PaneVis { col: c, clip: o - d * e(a, full), pane_dx: 0.0, content_dx: d * (1.0 - e(a, pre)), list_full: false, overlay: false, visible: true },
                    _ => if self.open { PaneVis { col: o, clip: o, pane_dx: 0.0, content_dx: 0.0, list_full: true, overlay: false, visible: true } }
                         else { PaneVis { col: c, clip: c, pane_dx: 0.0, content_dx: 0.0, list_full: false, overlay: false, visible: true } },
                }
            }
            Mode::Compact => {
                let e = |a: &PaneAnim, dur: f64| bezier_ease(OVERLAY_SPLINE, (t(a) / dur as f32).clamp(0.0, 1.0));
                match &self.pane {
                    // ClosedCompactLeft→OpenCompactOverlayLeft（:111-140）：裁剪 −Δ→0；PaneOverlaying（NavigationView.cpp:5523-5535）
                    Some(a) if a.opening && active(a, OVERLAY_OPEN) => PaneVis { col: c, clip: c + d * e(a, OVERLAY_OPEN), pane_dx: 0.0, content_dx: 0.0, list_full: true, overlay: true, visible: true },
                    // OpenCompactOverlayLeft→ClosedCompactLeft（:229-258）：裁剪 0→−Δ；IsPaneOpen=false 时即 PaneNotOverlaying
                    Some(a) if !a.opening && active(a, OVERLAY_CLOSE) => PaneVis { col: c, clip: o - d * e(a, OVERLAY_CLOSE), pane_dx: 0.0, content_dx: 0.0, list_full: false, overlay: false, visible: true },
                    _ => if self.open { PaneVis { col: c, clip: o, pane_dx: 0.0, content_dx: 0.0, list_full: true, overlay: true, visible: true } }
                         else { PaneVis { col: c, clip: c, pane_dx: 0.0, content_dx: 0.0, list_full: false, overlay: false, visible: true } },
                }
            }
            Mode::Minimal => {
                let e = |a: &PaneAnim, dur: f64| bezier_ease(OVERLAY_SPLINE, (t(a) / dur as f32).clamp(0.0, 1.0));
                match &self.pane {
                    // Closed→OpenOverlayLeft（:55-79）：PaneTransform −OpenPaneLength→0
                    Some(a) if a.opening && active(a, OVERLAY_OPEN) => PaneVis { col: 0.0, clip: o, pane_dx: -o * (1.0 - e(a, OVERLAY_OPEN)), content_dx: 0.0, list_full: true, overlay: true, visible: true },
                    // OpenOverlayLeft→Closed（:177-199）：PaneTransform 0→−OpenPaneLength
                    Some(a) if !a.opening && active(a, OVERLAY_CLOSE) => PaneVis { col: 0.0, clip: o, pane_dx: -o * e(a, OVERLAY_CLOSE), content_dx: 0.0, list_full: true, overlay: false, visible: true },
                    _ => PaneVis { col: 0.0, clip: o, pane_dx: 0.0, content_dx: 0.0, list_full: true, overlay: self.open, visible: self.open },
                }
            }
        }
    }
    pub fn animating(&self, now: f64) -> bool {
        self.pane.as_ref().map(|a| now - a.t0 < OVERLAY_OPEN.max(0.25)).unwrap_or(false)
            || self.ind.as_ref().map(|a| now - a.t0 < IND_DURATION).unwrap_or(false)
            || self.toggle.icon.animating(now) || self.back.icon.animating(now)
            || self.items.iter().chain(self.footer.iter()).any(|i| i.icon.animating(now))
    }

    // ---------- 布局 ----------
    /// 内容区（ContentGrid）矩形：SplitView 第 1 列（含内容 TranslateX）
    pub fn content_rect(&self, cx: &Ctx) -> Rect {
        let v = self.pane_vis(cx);
        let s = cx.scale;
        // 内容的 TranslateX（窗格开合动画）不参与排版，在绘制时按整像素平移（content_shift_px），与 WinUI 的 RenderTransform 一致
        let _ = v.content_dx;
        Rect::new(lr(v.col, s), 0.0, (self.size.0 - v.col).max(0.0), self.size.1)
    }
    fn minimal(&self) -> bool { self.mode == Mode::Minimal }
    /// ContentGrid 边框 / 圆角 / 外边距（Minimal 视觉状态改用 NavigationViewMinimal*，NavigationView.xaml:15-22）
    fn content_border(&self, cx: &Ctx) -> [f32; 4] {
        lr_thick(res_thick(cx, if self.minimal() { "NavigationViewMinimalContentGridBorderThickness" } else { "NavigationViewContentGridBorderThickness" }), cx.scale)
    }
    fn content_corner(&self, cx: &Ctx) -> [f32; 4] { res_corner(cx, if self.minimal() { "NavigationViewMinimalContentGridCornerRadius" } else { "NavigationViewContentGridCornerRadius" }) }
    /// ContentLeftPadding（UpdateBackAndCloseButtonsVisibility，NavigationView.cpp:5081-5150）：Minimal 时 = PaneToggleButtonWidth(资源) + 可见的返回/关闭按钮宽
    fn content_left_padding(&self, cx: &Ctx) -> f32 {
        if !self.minimal() { return 0.0; }
        let tw = res_num(cx, "PaneToggleButtonWidth");
        tw + if self.show_back() || self.show_close() { self.compact_len(cx) - 8.0 } else { 0.0 }
    }
    fn header_font(&self, cx: &Ctx) -> (f32, u16) { (cx.res.v_num(ev(cx, HD, setter(HD, "FontSize"))).unwrap_or(0.0), weight_of(cx.res.v_str(ev(cx, HD, setter(HD, "FontWeight"))))) }
    /// HeaderContent 矩形（第 1 行，MinHeight=PaneToggleButtonHeight，Margin=NavigationViewHeaderMargin / Minimal: NavigationViewMinimalHeaderMargin）
    pub fn header_rect(&self, cx: &Ctx) -> Rect {
        let s = cx.scale;
        let cr = self.content_rect(cx);
        let bt = self.content_border(cx);
        let m = if self.minimal() { res_thick(cx, "NavigationViewMinimalHeaderMargin") } else { cx.res.v_thick(ev(cx, HD, setter(HD, "Margin"))).unwrap_or([0.0; 4]) };
        let (fs, fw) = self.header_font(cx);
        let (_, _, lh) = cx.fonts.line(fs, fw);
        let h = res_num(cx, "PaneToggleButtonHeight").max(lr_ceil(lh, s));
        let x = cr.x + bt[0] + self.content_left_padding(cx) + m[0];
        Rect::new(lr(x, s), lr(cr.y + bt[1] + m[1], s), (cr.right() - x - m[2]).max(0.0), h)
    }
    /// 页面（ContentPresenter，第 2 行）左上角
    pub fn page_origin(&self, cx: &Ctx) -> (f32, f32) {
        let cr = self.content_rect(cx);
        let bt = self.content_border(cx);
        let hr = self.header_rect(cx);
        let visible = !self.header.is_empty(); // UpdateHeaderVisibility：Header 非空且 AlwaysShowHeader(默认 true)（NavigationView.cpp:5007-5012）
        (cr.x + bt[0], if visible { hr.bottom() } else { cr.y + bt[1] })
    }
    fn item_font(&self, cx: &Ctx) -> (f32, u16) {
        (cx.res.v_num(ev(cx, NVI, setter(NVI, "FontSize"))).unwrap_or(0.0), weight_of(cx.res.v_str(ev(cx, NVI, setter(NVI, "FontWeight")))))
    }
    /// 窗格内各行（PaneContentGrid，NavigationView.xaml:291-389）
    pub fn layout(&mut self, cx: &Ctx, win: (f32, f32)) {
        let s = cx.scale;
        self.size = win;
        self.set_width(win.0);
        let v = self.pane_vis(cx);
        let c = self.compact_len(cx);
        let (fs, fw) = self.item_font(cx);
        for i in 0..self.count() { let it = self.item_mut(i); if it.sh.is_none() { it.sh = Some(cx.fonts.shape(&it.label, fs, fw)); } }
        if self.header != self.hsh_text || (self.hsh.is_none() && !self.header.is_empty()) {
            let (hfs, hfw) = self.header_font(cx);
            self.hsh = if self.header.is_empty() { None } else { Some(cx.fonts.shape(&self.header, hfs, hfw)) };
            self.hsh_text = self.header.clone();
        }
        // PaneRoot 边框 1（RootSplitView.BorderThickness=NavigationViewBorderThickness，NavigationView.xaml:289）+ PaneContentGrid 外边距 −1,3（NavigationViewPaneContentGridMargin）
        let pb = lr_thick(res_thick(cx, "NavigationViewBorderThickness"), s);
        let pm = res_thick(cx, "NavigationViewPaneContentGridMargin");
        // 窗格滑入（最小模式）的平移不参与排版：条目按最终位置排，合成窗格层时整像素平移
        let _ = v.pane_dx;
        let px = pb[0] + pm[0];
        let pw = if v.list_full { self.open_len() - pb[0] - pb[2] - pm[0] - pm[2] } else { c }; // ListSizeCompact：PaneContentGrid.Width=CompactPaneLength（NavigationView.xaml:84）
        let top = pb[1] + pm[1];
        let bottom = win.1 - pb[3] - pm[3];
        // 第 1 行：返回按钮行，非 Overlay 且显示返回按钮时 c_backButtonHeight（NavigationView.cpp:5178-5196）
        let row1 = if self.mode != Mode::Minimal && self.show_back() { C_BACK_BUTTON_HEIGHT } else { 0.0 };
        // 第 2 行：TogglePaneButtonVisible → MinHeight NavigationViewPaneHeaderRowMinHeight（NavigationView.xaml:30-35）；内部 PaneHeaderContentBorderRow MinHeight=PaneToggleButtonHeight（cpp:5101-5104）
        let row2 = res_num(cx, "NavigationViewPaneHeaderRowMinHeight").max(res_num(cx, "PaneToggleButtonHeight"));
        // 条目：LayoutRoot MinHeight=NavigationViewItemOnLeftMinHeight，Margin=NavigationViewItemButtonMargin（主题资源 :451）
        let ih = res_num(cx, "NavigationViewItemOnLeftMinHeight");
        let im = res_thick(cx, "NavigationViewItemButtonMargin");
        let row_h = ih + im[1] + im[3];
        let mut y = top + row1 + row2;
        for i in 0..self.items.len() {
            self.items[i].rect = Rect::new(lr(px + im[0], s), lr(y + im[1], s), lr(pw - im[0] - im[2], s), ih);
            y += row_h;
        }
        // 页脚：FooterContentBorder Margin 0,0,0,4（xaml:377）+ 页脚条目贴底（ItemsContainerGrid 第 3 行）；内容放得下时分隔线折叠（UpdatePaneLayout，cpp:1705-1850）
        let mut fy = bottom - self.footer.len() as f32 * row_h;
        for f in self.footer.iter_mut() { f.rect = Rect::new(lr(px + im[0], s), lr(fy + im[1], s), lr(pw - im[0] - im[2], s), ih); fy += row_h; }
        // 两个视口：菜单区（ItemsContainerGrid 第 0 行，* 高）与页脚区（第 3 行）；其间 FooterContentBorder 的外边距（xaml:377）
        let foot_top = bottom - self.footer.len() as f32 * row_h;
        let fm = cx.res.v_thick(ev(cx, NV, attr(NV, "FooterContentBorder", "Margin"))).unwrap_or([0.0; 4]);
        let menu_top = top + row1 + row2;
        self.menu_view = Rect::new(px, menu_top, pw, (foot_top - fm[1] - fm[3] - menu_top).max(0.0));
        self.footer_view = Rect::new(px, foot_top, pw, (bottom - foot_top).max(0.0));
        // 按钮栏 ButtonHolderGrid（xaml:186，Margin=NavigationViewButtonHolderGridMargin）
        let hm = res_thick(cx, "NavigationViewButtonHolderGridMargin");
        let bm = if self.minimal() { [4.0, 2.0, 0.0, 2.0] } else { cx.res.v_thick(ev(cx, BK, setter(BK, "Margin"))).unwrap_or([0.0; 4]) }; // Minimal：NavigationBackButtonSmallStyle Margin 4,2,0,2
        let bh = cx.res.v_num(ev(cx, BK, setter(BK, "Height"))).unwrap_or(0.0);
        let bw = c - 8.0; // Width = TemplateSettings.SmallerPaneToggleButtonWidth（NavigationView.cpp:2029-2049）
        self.back.rect = Rect::new(bm[0], hm[1] + bm[1], bw, bh);
        // 汉堡按钮：Width = PaneToggleButtonWidth = CompactPaneLength（UpdatePaneToggleSize，cpp:5038-5079）；Overlay 时左边距 c_backButtonWidth，否则上边距 c_backButtonHeight（cpp:5380-5389）
        let tm = if self.show_back() || self.show_close() { if self.minimal() { [C_BACK_BUTTON_WIDTH, 0.0] } else { [0.0, C_BACK_BUTTON_HEIGHT] } } else { [0.0, 0.0] };
        let th = cx.res.v_num(ev(cx, TG, setter(TG, "MinHeight"))).unwrap_or(0.0);
        let tp = cx.res.v_thick(ev(cx, TG, setter(TG, "Padding"))).unwrap_or([0.0; 4]);
        self.toggle.rect = Rect::new(tm[0], hm[1] + tm[1], c, th + tp[1] + tp[3]);
    }

    // ---------- 绘制 ----------
    /// ContentGrid 背景/边框 + Header（位于内容层，随内容 TranslateX 移动）
    pub fn paint_content(&mut self, cv: &mut Canvas, cx: &Ctx) {
        let s = cx.scale;
        let cr = self.content_rect(cx);
        let bg = res_brush(cx, "NavigationViewContentBackground");
        let bb = res_brush(cx, "NavigationViewContentGridBorderBrush");
        paint_border(cv, &BorderSpec { rect: cr, thickness: self.content_border(cx), corner: self.content_corner(cx), background: bg.as_ref(), border: bb.as_ref(), bg_outer: false });
        if let Some(sh) = &self.hsh {
            let hr = self.header_rect(cx);
            let (fs, fw) = self.header_font(cx);
            let (asc, _, _) = cx.fonts.line(fs, fw);
            let fg = solid(cx.res.brush("TextFillColorPrimaryBrush"));
            cx.fonts.draw(cv, sh, hr.x, lr(hr.y, s) + asc, fg, Some(Rect::new(cr.x, cr.y, cr.w, cr.h)));
        }
    }
    fn pointer_state(it: &NavItem, sel: bool) -> &'static str {
        let pr = it.pressed && it.over;
        match (sel, pr, it.over) { (true, true, _) => "PressedSelected", (true, false, true) => "PointerOverSelected", (true, _, _) => "Selected", (false, true, _) => "Pressed", (false, false, true) => "PointerOver", _ => "Normal" }
    }
    /// 窗格（裁剪层）+ 按钮栏；窗格位于内容之上（PaneRoot Canvas.ZIndex=1，SplitView_themeresources.xaml:700）
    pub fn paint_pane(&mut self, cv: &mut Canvas, cx: &Ctx) {
        let s = cx.scale;
        let v = self.pane_vis(cx);
        if v.visible && v.clip > 0.0 {
            let clip = Rect::new(0.0, 0.0, (v.clip + v.pane_dx).max(0.0).min(self.size.0), self.size.1);
            // 离屏层只覆盖窗格与当前画布（局部重绘区域）的交集；像素网格与整窗绘制一致（窗口原点对齐）
            // 离屏层跨帧复用；局部重绘时只清除、重画、合成区域那一块（像素网格与整窗绘制相同 → 结果逐位一致）
            let rg = crate::vis::canvas_region(cv);
            let (lw, lh) = ((self.open_len() * s).ceil().max(1.0) as u32, (self.size.1 * s).ceil().max(1.0) as u32);
            let lim = ((v.clip.max(0.0).min(self.size.0) * s).ceil().max(1.0) as u32, (clip.h * s).ceil().max(1.0) as u32); // 层内（未平移）要合成的宽度
            if clip.w > 0.0 && crate::vis::intersects(clip, rg) {
                let (mut lc, reused) = match self.layer.take() { Some(c) if c.pm.width() == lw && c.pm.height() == lh && c.scale == s => (c, true), _ => (Canvas::new(lw, lh, s), false) };
                // 层内容按视觉指纹缓存：没变就直接合成（窗格开合动画中层内容不变，只有裁剪宽度在变）；变了整层重画
                let lk = self.layer_vis(cx, &v);
                if !(reused && self.layer_key == Some(lk)) {
                lc.off = (0.0, 0.0);
                lc.region = None;
                lc.clear_region(0);
                // PaneRoot：PaneOverlaying 时背景 NavigationViewDefaultPaneBackground、边框 NavigationViewItemSeparatorForeground；
                // PaneNotOverlaying 时边框 Transparent、背景 NavigationViewExpandedPaneBackground（NavigationView.xaml:146-151）
                let o = self.open_len();
                let pr = Rect::new(0.0, 0.0, o, self.size.1);
                let (bg, bb) = if v.overlay { (res_brush(cx, "NavigationViewDefaultPaneBackground"), res_brush(cx, "NavigationViewItemSeparatorForeground")) }
                               else { (res_brush(cx, "NavigationViewExpandedPaneBackground"), None) };
                let oc = res_corner(cx, "OverlayCornerRadius"); // RootSplitView.CornerRadius = RightCornerRadiusFilter(OverlayCornerRadius)（xaml:289）
                paint_border(&mut lc, &BorderSpec { rect: pr, thickness: lr_thick(res_thick(cx, "NavigationViewBorderThickness"), s), corner: [0.0, oc[1], oc[2], 0.0], background: bg.as_ref(), border: bb.as_ref(), bg_outer: false });
                for i in 0..self.count() { self.paint_item(&mut lc, cx, i, v.list_full); }
                self.paint_indicators(&mut lc, cx);
                self.layer_key = Some(lk);
                }
                cv.composite_aligned(&lc, (v.pane_dx * s).round() as i32, 0, lim);
                self.layer = Some(lc);
            }
        }
        self.paint_buttons(cv, cx);
    }
    fn paint_item(&mut self, cv: &mut Canvas, cx: &Ctx, i: usize, list_full: bool) {
        let s = cx.scale;
        let sel = i == self.selected;
        let it = self.item(i);
        let r = it.rect;
        let states = [Self::pointer_state(it, sel)];
        let enabled = it.enabled;
        // Disabled：LayoutRoot.Opacity = ListViewItemDisabledThemeOpacity（主题资源 :497-503）→ 整体离屏合成
        let op = if enabled { 1.0 } else { res_num(cx, "ListViewItemDisabledThemeOpacity") };
        let mut layer = if op < 1.0 { Some({ let mut c = Canvas::new(cv.pm.width(), cv.pm.height(), s); c.off = cv.off; c }) } else { None };
        let target: &mut Canvas = match layer.as_mut() { Some(l) => l, None => cv };
        let corner = cx.res.v_corner(ev(cx, NVI, setter(NVI, "CornerRadius"))).unwrap_or([0.0; 4]); // LayoutRoot.CornerRadius ← Presenter ← NavigationViewItem.CornerRadius
        let bg = cx.res.v_brush(st_val(cx, PR, &states, "LayoutRoot", "Background")).or_else(|| cx.res.v_brush(ev(cx, PR, setter(PR, "Background"))));
        paint_border(target, &BorderSpec { rect: r, thickness: [0.0; 4], corner, background: bg.as_ref(), border: None, bg_outer: true });
        let fg = solid(cx.res.v_brush(st_val(cx, PR, &states, "ContentPresenter", "Foreground")).or_else(|| cx.res.v_brush(ev(cx, PR, setter(PR, "Foreground")))));
        let ifg = solid(cx.res.v_brush(st_val(cx, PR, &states, "Icon", "Foreground")).or_else(|| cx.res.v_brush(ev(cx, PR, setter(PR, "Foreground")))));
        // 图标列宽 = SmallerIconWidth = CompactPaneLength − 8（NavigationViewItemPresenter.cpp:296）；IconBox 高 NavigationViewItemOnLeftIconBoxHeight，水平居中
        let icw = self.compact_len(cx) - 8.0;
        let isz = res_num(cx, "NavigationViewItemOnLeftIconBoxHeight");
        let (ix, iy) = (lr(r.x + (icw - isz) * 0.5, s), lr(r.y + (r.h - isz) * 0.5, s));
        let anim_state = icon_state(PR, &states, "Icon");
        let (now, anim) = (cx.now, cx.anim);
        let glyph = it.glyph;
        let av = it.anim_icon;
        if let Some(av) = av {
            let it = self.item_mut(i);
            it.icon.set(av, anim_state, now, anim);
            it.icon.tick(av, now, anim);
            let k = isz / av.size[1];
            av.render(target, target.xf().pre_translate(ix, iy).pre_scale(k, k), it.icon.progress(), ifg);
        } else if let Some(g) = glyph {
            // 条目图标是 SymbolIcon：先按 ConvertSymbolValueToGlyph（icon.cpp:461）换码位
            match cx.fonts.icon(crate::gen::icons::symbol_glyph(g), isz) {
                Some(IconSrc::Glyph(gs, fi)) => { let (asc, desc, _) = cx.fonts.line_of(fi, isz); cx.fonts.draw(target, &gs, ix, lr(iy + (isz - (asc + desc)) * 0.5, s) + asc, ifg, None); }
                Some(IconSrc::Vector(vi)) => cx.fonts.draw_vector_icon(target, vi, ix, iy, isz, ifg),
                None => {}
            }
        }
        // ContentPresenter：第 1 列，Margin=NavigationViewItemContentPresenterMargin；ContentGrid 右边距 14；ClosedCompactAndTopLevelItem 时列宽为 0（主题资源 :584-597）
        if list_full {
            let it = self.item(i);
            if let Some(sh) = &it.sh {
                let m = res_thick(cx, "NavigationViewItemContentPresenterMargin");
                let cg_right = cx.res.v_thick(ev(cx, PR, attr(PR, "ContentGrid", "Margin"))).unwrap_or([0.0; 4])[2];
                let (fs, fw) = self.item_font(cx);
                let (asc, _, lh) = cx.fonts.line(fs, fw);
                let tx = lr(r.x + icw + m[0], s);
                let avail = (r.h - m[1] - m[3]).max(0.0);
                let ty = lr(r.y + m[1] + (avail - lr_ceil(lh, s)) * 0.5, s);
                let clip = Rect::new(tx, r.y, (r.right() - cg_right - m[2] - tx).max(0.0), r.h);
                cx.fonts.draw(target, sh, tx, ty + asc, fg, Some(clip));
            }
        }
        if let Some(l) = layer { cv.composite(&l, cv.off.0, cv.off.1, 1.0, op); }
        // 键盘焦点：UseSystemFocusVisuals，焦点目标 LayoutRoot（Control.IsTemplateFocusTarget，主题资源 :451）
        if self.kbd && self.focus == Some(NavFocus::Item(i)) { paint_focus(cv, cx, r, [0.0; 4], corner); }
    }
    /// 选中指示条：SelectionIndicator（3×16，RadiusX/Y=NavigationViewSelectionIndicatorRadius，Fill=NavigationViewSelectionIndicatorForeground），
    /// 位于 LayoutRoot 左侧、垂直居中（主题资源 :599-603）；切换时按 PlayIndicatorAnimations 播放
    fn paint_indicators(&mut self, cv: &mut Canvas, cx: &Ctx) {
        let s = cx.scale;
        let (w, h, rad) = (res_num(cx, "NavigationViewSelectionIndicatorWidth"), res_num(cx, "NavigationViewSelectionIndicatorHeight"), res_num(cx, "NavigationViewSelectionIndicatorRadius"));
        let fill = res_brush(cx, "NavigationViewSelectionIndicatorForeground");
        let Some(fill) = fill else { return };
        let base = |i: usize| { let r = self.item(i).rect; (r.x, lr(r.y + (r.h - h) * 0.5, s)) };
        // 指示条动画作用在指示条自身的 Visual 上，仍受所在 ScrollViewer 视口裁剪：从菜单项切到页脚的设置项时，
        // 旧指示条滑出菜单区即被裁掉，新指示条只在设置项那一行的视口里出现（看起来像直接出现）。
        // 指示条位于条目模板的 LayoutRoot 之内（NavigationView_themeresources.xaml:451、600-602），LayoutRoot 有 CornerRadius 且有子元素，
        // WinUI 会给它加圆角裁剪、连子元素一起裁（framework.cpp:2682-2707 UpdateRequiresCompNodeForRoundedCorners；uielement.cpp:13458-13462）。
        // 所以指示条的拉伸动画只在各自条目之内可见：远距离切换时中间那段路看不到，旧条在本条目内伸到边缘后消失，新条从边缘进入后收缩。
        let corner = cx.res.v_corner(ev(cx, NVI, setter(NVI, "CornerRadius"))).unwrap_or([0.0; 4]);
        let draw = |cv: &mut Canvas, x: f32, y: f32, pos: f32, scale: f32, center: f32, op: f32, clip: Option<Rect>| {
            if op <= 0.0 { return; }
            let m = clip.and_then(|r| {
                let p = rounded_corners_path(r, corner, None, true)?;
                let mut mk = tiny_skia::Mask::new(cv.pm.width(), cv.pm.height())?;
                mk.fill_path(&p, tiny_skia::FillRule::Winding, true, cv.xf());
                Some(mk)
            });
            let rect = Rect::new(0.0, 0.0, w, h);
            let Some(path) = rounded_corners_path(rect, [rad; 4], None, true) else { return };
            let xf = cv.xf().pre_translate(x, y + pos + center).pre_scale(1.0, scale).pre_translate(0.0, -center);
            let col = match &fill { Brush::Solid(c) => mul_alpha(*c, op), _ => 0 };
            if let Some(mut p) = cv.paint(&Brush::Solid(col), rect) { p.anti_alias = true; cv.pm.fill_path(&path, &p, tiny_skia::FillRule::Winding, xf, m.as_ref()); }
        };
        let active = self.ind.as_ref().filter(|a| cx.anim && cx.now - a.t0 < IND_DURATION);
        match active {
            // 静止时不裁剪（菜单滚动尚未实现，条目可能画在视口之外）；裁剪只在切换动画中生效
            None => { let (x, y) = base(self.selected); draw(cv, x, y, 0.0, 1.0, 0.0, 1.0, None); }
            Some(a) => {
                let (px, py) = base(a.prev);
                let (nx, ny) = base(a.next);
                let d = ny - py; // nextPos − prevPos（TransformToVisual(PaneContentGrid)，cpp:2270-2290）
                let p = ((cx.now - a.t0) / IND_DURATION) as f32;
                let tc = cx.now - a.t0;
                let ind = |from: f32, to: f32, out: bool| -> (f32, f32, f32, f32) {
                    let s1 = (to - from).abs() / h + 1.0;
                    let pos = if p < IND_STEP { from } else { to }; // 0.333 处单步（IsFinalStepSingleFrame）
                    let scale = if p < IND_STEP { 1.0 + (s1 - 1.0) * bezier_ease(IND_FRAME1, p / IND_STEP) } else { s1 + (1.0 - s1) * bezier_ease(IND_FRAME2, (p - IND_STEP) / (1.0 - IND_STEP)) };
                    let center = if (tc < IND_CENTER_DURATION) == (from < to) { 0.0 } else { h };
                    let op = if out && p >= IND_STEP { 1.0 - bezier_ease(IND_FRAME2, (p - IND_STEP) / (1.0 - IND_STEP)) } else { 1.0 };
                    (pos, scale, center, op)
                };
                let (pp, ps, pc, po) = ind(0.0, d, true);
                draw(cv, px, py, pp, ps, pc, po, Some(self.item(a.prev).rect));
                let (np, ns, nc, no) = ind(-d, 0.0, false);
                draw(cv, nx, ny, np, ns, nc, no, Some(self.item(a.next).rect));
            }
        }
    }
    fn btn_state(b: &Btn, enabled: bool) -> &'static str { if !enabled { "Disabled" } else if b.key || (b.pressed && b.over) { "Pressed" } else if b.over { "PointerOver" } else { "Normal" } }
    fn paint_buttons(&mut self, cv: &mut Canvas, cx: &Ctx) {
        let s = cx.scale;
        let (now, anim) = (cx.now, cx.anim);
        // 返回/关闭按钮（NavigationBackButtonNormalStyle / Minimal：NavigationBackButtonSmallStyle）：RootGrid 背景 + 16×16 AnimatedIcon(AnimatedBackVisualSource)
        if self.show_back() || self.show_close() {
            let enabled = self.show_close() || self.back_enabled; // IsEnabled = IsBackEnabled（xaml:187）；关闭按钮始终可用
            let st = [Self::btn_state(&self.back, enabled)];
            let r = self.back.rect;
            let corner = cx.res.v_corner(ev(cx, BK, setter(BK, "CornerRadius"))).unwrap_or([0.0; 4]);
            let bg = cx.res.v_brush(st_val(cx, BK, &st, "RootGrid", "Background")).or_else(|| cx.res.v_brush(ev(cx, BK, setter(BK, "Background"))));
            paint_border(cv, &BorderSpec { rect: r, thickness: [0.0; 4], corner, background: bg.as_ref(), border: None, bg_outer: true });
            let fg = solid(cx.res.v_brush(st_val(cx, BK, &st, "Content", "Foreground")).or_else(|| cx.res.v_brush(ev(cx, BK, setter(BK, "Foreground")))));
            let isz = cx.res.v_num(ev(cx, BK, attr(BK, "Content", "Width"))).unwrap_or(0.0);
            self.back.icon.set(&BACK, icon_state(BK, &st, "Content"), now, anim);
            self.back.icon.tick(&BACK, now, anim);
            let (ix, iy) = (lr(r.x + (r.w - isz) * 0.5, s), lr(r.y + (r.h - isz) * 0.5, s));
            let k = isz / BACK.size[1];
            BACK.render(cv, cv.xf().pre_translate(ix, iy).pre_scale(k, k), self.back.icon.progress(), fg);
        }
        // 汉堡按钮（PaneToggleButtonStyle）：LayoutRoot 高 MinHeight、Margin=Padding、圆角 ControlCornerRadius；图标 Border 宽 = MinWidth（模板本地值 SmallerPaneToggleButtonWidth）
        let st = [Self::btn_state(&self.toggle, true)];
        let r = self.toggle.rect;
        let tp = cx.res.v_thick(ev(cx, TG, setter(TG, "Padding"))).unwrap_or([0.0; 4]);
        let lrt = r.deflate(tp);
        let corner = cx.res.v_corner(ev(cx, TG, setter(TG, "CornerRadius"))).unwrap_or([0.0; 4]);
        let bg = cx.res.v_brush(st_val(cx, TG, &st, "LayoutRoot", "Background")).or_else(|| cx.res.v_brush(ev(cx, TG, setter(TG, "Background"))));
        paint_border(cv, &BorderSpec { rect: lrt, thickness: [0.0; 4], corner, background: bg.as_ref(), border: None, bg_outer: true });
        let fg = solid(cx.res.v_brush(st_val(cx, TG, &st, "Icon", "Foreground")).or_else(|| cx.res.v_brush(ev(cx, TG, setter(TG, "Foreground")))));
        let isz = cx.res.v_num(ev(cx, TG, attr(TG, "Icon", "Width"))).unwrap_or(0.0);
        let bw = self.compact_len(cx) - 8.0;
        self.toggle.icon.set(&GLOBAL_NAV, icon_state(TG, &st, "Icon"), now, anim);
        self.toggle.icon.tick(&GLOBAL_NAV, now, anim);
        let (ix, iy) = (lr(lrt.x + (bw - isz) * 0.5, s), lr(lrt.y + (lrt.h - isz) * 0.5, s));
        let k = isz / GLOBAL_NAV.size[1];
        GLOBAL_NAV.render(cv, cv.xf().pre_translate(ix, iy).pre_scale(k, k), self.toggle.icon.progress(), fg);
        if self.kbd && self.focus == Some(NavFocus::Toggle) { paint_focus(cv, cx, r, [0.0; 4], corner); } // FocusVisualMargin=0（xaml:197）
    }

    // ---------- 输入 ----------
    /// 指针是否落在 NavigationView 自身的部件上（按钮栏 / 可见窗格 / 浮层轻触关闭层）
    pub fn hit(&self, cx: &Ctx, x: f32, y: f32) -> bool {
        let v = self.pane_vis(cx);
        let in_btn = self.toggle.rect.contains(x, y) || ((self.show_back() || self.show_close()) && self.back.rect.contains(x, y));
        in_btn || (v.visible && x < (v.clip + v.pane_dx).min(self.open_len())) || (v.overlay && self.open)
    }
    fn item_at(&self, cx: &Ctx, x: f32, y: f32) -> Option<usize> {
        let v = self.pane_vis(cx);
        if !v.visible || x >= v.clip + v.pane_dx { return None; }
        (0..self.count()).find(|&i| self.item(i).enabled && self.item(i).rect.contains(x, y))
    }
    /// 返回 Some(新选中项) 表示选择变化（ItemInvoked）
    pub fn input(&mut self, e: &Input, cx: &Ctx) -> Option<usize> {
        let (now, anim) = (cx.now, cx.anim);
        match *e {
            Input::Move(x, y) => {
                let hit = self.item_at(cx, x, y);
                for i in 0..self.count() { let it = self.item_mut(i); it.over = hit == Some(i); }
                self.toggle.over = self.toggle.rect.contains(x, y);
                self.back.over = (self.show_back() || self.show_close()) && self.back.rect.contains(x, y);
                None
            }
            Input::Down(x, y, _) => {
                if self.toggle.rect.contains(x, y) { self.toggle.pressed = true; return None; }
                if (self.show_back() || self.show_close()) && self.back.rect.contains(x, y) { self.back.pressed = true; return None; }
                if let Some(i) = self.item_at(cx, x, y) { self.item_mut(i).pressed = true; return None; }
                // LightDismissLayer：浮层打开时点在窗格外 → 关闭窗格（SplitView 轻触关闭）
                let v = self.pane_vis(cx);
                if v.overlay && self.open && x >= v.clip + v.pane_dx { self.set_open(false, now, anim); }
                None
            }
            Input::Up(x, y) => {
                let mut out = None;
                if self.toggle.pressed && self.toggle.rect.contains(x, y) { self.toggle_pane(now, anim); }
                if self.back.pressed && self.back.rect.contains(x, y) && self.show_close() { self.set_open(false, now, anim); }
                if let Some(i) = (0..self.count()).find(|&i| self.item(i).pressed) {
                    if self.item_at(cx, x, y) == Some(i) { out = self.select(i, now, anim); }
                }
                self.toggle.pressed = false; self.back.pressed = false;
                for i in 0..self.count() { self.item_mut(i).pressed = false; }
                out
            }
            Input::Leave => { self.toggle.over = false; self.back.over = false; for i in 0..self.count() { self.item_mut(i).over = false; } None }
            Input::Blur => { self.toggle.pressed = false; self.toggle.key = false; for i in 0..self.count() { self.item_mut(i).pressed = false; } None }
            _ => None,
        }
    }
    /// 选择条目：指示条动画（AnimateSelectionChanged，cpp:2239-2361）+ 非 Expanded 时关闭窗格（cpp:5293-5299）
    pub fn select(&mut self, i: usize, now: f64, anim: bool) -> Option<usize> {
        if i >= self.count() || !self.item(i).enabled { return None; }
        if self.mode != Mode::Expanded && self.open { self.set_open(false, now, anim); }
        if i == self.selected { return None; }
        let busy_same = self.ind.as_ref().map(|a| now - a.t0 < IND_DURATION && a.next == i).unwrap_or(false);
        if !busy_same { self.ind = if anim { Some(IndAnim { prev: self.selected, next: i, t0: now }) } else { None }; }
        self.selected = i;
        Some(i)
    }
    /// 键盘（焦点在 NavigationView 内时）：Enter/Space 触发；↑/↓ 在条目间移动焦点
    pub fn key(&mut self, vk: u32, down: bool, now: f64, anim: bool) -> Option<usize> {
        match (self.focus, vk, down) {
            (Some(NavFocus::Toggle), 0x0D, true) => { self.toggle_pane(now, anim); None }
            (Some(NavFocus::Toggle), 0x20, true) => { self.toggle.key = true; None }
            (Some(NavFocus::Toggle), 0x20, false) => { if std::mem::take(&mut self.toggle.key) { self.toggle_pane(now, anim); } None }
            (Some(NavFocus::Item(i)), 0x0D | 0x20, true) => self.select(i, now, anim),
            (Some(NavFocus::Item(i)), 0x26 | 0x28, true) => {
                let n = self.count();
                let mut j = i;
                for _ in 0..n { j = if vk == 0x28 { (j + 1) % n } else { (j + n - 1) % n }; if self.item(j).enabled { break; } }
                self.focus = Some(NavFocus::Item(j));
                None
            }
            _ => None,
        }
    }
    /// Tab 顺序中的 NavigationView 焦点停靠点：汉堡按钮 → 选中条目（ItemsRepeater TabNavigation=Once）
    pub fn tab_stops(&self) -> [NavFocus; 2] { [NavFocus::Toggle, NavFocus::Item(self.selected)] }
    /// Expanded 且窗格打开时页面原点（用于计算演示窗口的初始尺寸）
    pub fn expanded_origin(&self, cx: &Ctx) -> (f32, f32) {
        let bt = lr_thick(res_thick(cx, "NavigationViewContentGridBorderThickness"), cx.scale);
        let m = cx.res.v_thick(ev(cx, HD, setter(HD, "Margin"))).unwrap_or([0.0; 4]);
        let (fs, fw) = self.header_font(cx);
        let (_, _, lh) = cx.fonts.line(fs, fw);
        (OPEN_PANE_LENGTH + bt[0], bt[1] + m[1] + res_num(cx, "PaneToggleButtonHeight").max(lr_ceil(lh, cx.scale)))
    }
    /// headless 状态矩阵用：直接设置按钮/条目的交互状态
    pub fn demo_toggle(&mut self, over: bool, pressed: bool) { self.toggle.over = over; self.toggle.pressed = pressed; }
    pub fn demo_back(&mut self, over: bool, pressed: bool) { self.back.over = over; self.back.pressed = pressed; }
    pub fn item_rect(&self, i: usize) -> Rect { self.item(i).rect }
    pub fn toggle_rect(&self) -> Rect { self.toggle.rect }
    pub fn back_rect(&self) -> Rect { self.back.rect }
}

/// 局部重绘用：导航栏的布局指纹、各部件（条目 / 汉堡 / 返回）的指纹与区域、窗格动画信息
pub struct NavDamage { pub size: (f32, f32), pub layout: u64, pub parts: Vec<(u64, Rect)>, pub pane_anim: bool, pub extent: f32, pub content_moves: bool, pub ind_anim: bool, pub ind_strip: Rect }
impl NavView {
    pub fn damage_info(&self, cx: &Ctx) -> NavDamage {
        use crate::vis::{inflate, V};
        let now = cx.now;
        let v = self.pane_vis(cx);
        let mut l = V::default();
        l.u(self.mode as u64).b(self.open).s(&self.header).u(self.selected as u64).b(v.list_full).b(v.overlay).b(v.visible);
        let pane_anim = self.pane.as_ref().map(|a| cx.anim && now - a.t0 < OVERLAY_OPEN.max(0.25)).unwrap_or(false);
        let foc = |f: NavFocus| self.focus == Some(f) && self.kbd;
        let mut parts = Vec::with_capacity(self.count() + 2);
        for i in 0..self.count() {
            let it = self.item(i);
            let mut k = V::default();
            k.r(it.rect).b(it.over).b(it.pressed).b(it.enabled).b(i == self.selected).b(foc(NavFocus::Item(i))).f(it.icon.progress()).anim(it.icon.animating(now), now);
            parts.push((k.key(), inflate(it.rect, 4.0)));
        }
        for (b, f) in [(&self.toggle, Some(NavFocus::Toggle)), (&self.back, None)] {
            let mut k = V::default();
            k.r(b.rect).b(b.over).b(b.pressed).b(b.key).f(b.icon.progress()).anim(b.icon.animating(now), now)
                .b(f.map(|f| foc(f)).unwrap_or(false)).b(self.back_enabled).b(self.show_back()).b(self.show_close());
            parts.push((k.key(), inflate(b.rect, 4.0)));
        }
        let ind_anim = self.ind.as_ref().map(|a| cx.anim && now - a.t0 < IND_DURATION).unwrap_or(false);
        let c = self.compact_len(cx);
        let extent = if v.visible { (v.clip + v.pane_dx).max(c) } else { c * 2.0 };
        NavDamage { size: self.size, layout: l.key(), parts, pane_anim, extent: extent.min(self.size.0), content_moves: v.content_dx != 0.0, ind_anim, ind_strip: Rect::new(v.pane_dx, 0.0, c, self.size.1) }
    }
}

impl NavView {
    /// 内容区当前的整像素平移量（窗格开合动画的 TranslateX）
    pub fn content_shift_px(&self, cx: &Ctx) -> i32 { (self.pane_vis(cx).content_dx * cx.scale).round() as i32 }
    /// 窗格开合动画是否在进行
    pub fn pane_animating(&self, cx: &Ctx) -> bool { self.pane.as_ref().map(|a| cx.anim && cx.now - a.t0 < OVERLAY_OPEN.max(0.25)).unwrap_or(false) }
    /// 缓存失效（主题、强调色、尺寸变化时由场景调用）
    pub fn invalidate(&mut self) { self.layer_key = None; }
    /// 窗格层的视觉指纹：条目状态与位置、选中项、指示条动画、窗格样式（不含裁剪宽度——它只影响合成范围）
    fn layer_vis(&self, cx: &Ctx, v: &PaneVis) -> u64 {
        let mut k = crate::vis::V::default();
        k.b(v.overlay).b(v.list_full).f(self.size.0).f(self.size.1).f(cx.scale).u(cx.res.theme as u64).u(self.selected as u64).b(self.kbd);
        for i in 0..self.count() {
            let it = self.item(i);
            k.r(it.rect).b(it.over).b(it.pressed).b(it.enabled).f(it.icon.progress()).b(it.icon.animating(cx.now)).b(self.focus == Some(NavFocus::Item(i)));
        }
        let ind = self.ind.as_ref().map(|a| cx.anim && cx.now - a.t0 < IND_DURATION).unwrap_or(false);
        k.anim(ind, cx.now);
        k.key()
    }
}
