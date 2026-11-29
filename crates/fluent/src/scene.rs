//! 演示外壳：NavigationView（PaneDisplayMode=Auto，按窗口宽度自动 Expanded / Compact / Minimal）承载各控件演示页。
//! 页面边距/间距是演示排版常量，不属于控件样式；控件本身的一切数值来自 gen::tokens。
use crate::canvas::Canvas;
use crate::card::SettingsCard;
use crate::dialog::Dialog;
use crate::expander::Expander;
use crate::controls::*;
use crate::geom::Rect;
use crate::gen::tokens;
use crate::nav::{NavFocus, NavItem, NavView, EXPANDED_MODE_THRESHOLD};
use crate::progress::ProgressRing;
use crate::infobar::{InfoBar, Severity};
use crate::res::*;
use crate::ui::*;
use crate::vis::{intersects, V};
use crate::scroll::ScrollBar;
use crate::toggle::ToggleSwitch;

/// 一次更新需要重绘的区域（DIP）；full = 整窗
pub struct Damage { pub full: bool, pub rects: Vec<Rect> }

pub enum W { Label(Label), Button(Button), Check(CheckBox), Text(TextBox), Card(SettingsCard), Exp(Expander), Ring(ProgressRing), Info(InfoBar), Toggle(ToggleSwitch) }
pub struct Item { pub id: &'static str, pub sample: bool, pub base_enabled: bool, pub w: W, pub owner: Option<usize>, pub in_content: bool, pub page: usize }
impl Item { pub fn w_rect(&self) -> Rect { self.w.rect() } }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action { None, ToggleTheme, ToggleMica }
/// 演示页排版常量（非控件样式）
const MX: f32 = 36.0;
const MY: f32 = 24.0;
const GAP: f32 = 12.0;
const SEC: f32 = 28.0;
const CARD_W: f32 = 640.0;
const CARD_GAP: f32 = 4.0;
/// InfoBar 演示宽度（排版常量）与长消息（WinUI-Gallery@6da9e3ab InfoBarPage.xaml.cs:43、49）
const IB_W: f32 = 400.0;
const IB_SHORT: &str = "A short essential app message.";
const IB_LONG: &str = "A long essential app message for your users to be informed of, acknowledge, or take action on. Lorem ipsum dolor sit amet, consectetur adipiscing elit. Proin dapibus dolor vitae justo rutrum, ut lobortis nibh mattis. Aenean id elit commodo, semper felis nec.";
/// 演示页：与 NavigationView 的一个条目对应
pub struct Page { pub title: &'static str, rows: Vec<(f32, Vec<usize>)> }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stop { Nav(NavFocus), Item(usize) }

impl W {
    fn rect(&self) -> Rect { match self { W::Label(l) => l.rect, W::Button(b) => b.rect, W::Check(c) => c.rect, W::Text(t) => t.rect, W::Card(k) => k.rect, W::Exp(x) => x.rect, W::Ring(r) => r.rect, W::Info(b) => b.rect, W::Toggle(t) => t.rect } }
    fn set_rect(&mut self, r: Rect) {
        match self { W::Label(l) => l.rect = r, W::Button(b) => b.rect = r, W::Check(c) => c.rect = r, W::Text(t) => { let w = t.rect.w; t.rect = Rect { w, ..r }; } W::Card(k) => k.rect = r, W::Exp(x) => x.rect = r, W::Ring(g) => g.rect = r, W::Info(b) => b.place(r), W::Toggle(t) => t.rect = r }
    }
    fn measure(&mut self, cx: &Ctx) -> (f32, f32) { match self { W::Label(l) => l.measure(cx), W::Button(b) => b.measure(cx), W::Check(c) => c.measure(cx), W::Text(t) => t.measure(cx), W::Card(k) => k.measure(cx), W::Exp(x) => x.measure(cx), W::Ring(r) => r.measure(cx), W::Info(b) => b.measure(cx), W::Toggle(t) => t.measure(cx) } }
    fn paint(&mut self, cv: &mut Canvas, cx: &Ctx) { match self { W::Label(l) => l.paint(cv, cx), W::Button(b) => b.paint(cv, cx), W::Check(c) => c.paint(cv, cx), W::Text(t) => t.paint(cv, cx), W::Card(k) => k.paint(cv, cx), W::Exp(x) => x.paint(cv, cx), W::Ring(r) => r.paint(cv, cx), W::Info(b) => b.paint(cv, cx), W::Toggle(t) => t.paint(cv, cx) } }
    fn interactive(&self) -> bool { match self { W::Label(_) | W::Ring(_) => false, W::Info(b) => b.open && b.closable, W::Toggle(_) => true, W::Card(k) => k.clickable, W::Exp(x) => x.enabled, _ => true } }
    fn is_enabled(&self) -> bool { match self { W::Label(_) | W::Ring(_) => true, W::Button(b) => b.enabled, W::Check(c) => c.enabled, W::Text(t) => t.enabled, W::Card(k) => k.enabled, W::Exp(x) => x.enabled, W::Info(b) => b.close.enabled, W::Toggle(t) => t.enabled } }
    fn focusable(&self) -> bool { match self { W::Button(b) => b.enabled, W::Check(c) => c.enabled, W::Text(t) => t.enabled, W::Card(k) => k.clickable && k.enabled, W::Exp(x) => x.enabled, W::Info(b) => b.open && b.closable && b.close.enabled, W::Toggle(t) => t.enabled, _ => false } }
    fn set_focus(&mut self, f: bool, kbd: bool, now: f64) {
        match self { W::Button(b) => { b.focused = f; b.kbd = kbd; } W::Check(c) => { c.focused = f; c.kbd = kbd; } W::Text(t) => t.set_focus(f, kbd, now), W::Card(k) => { k.focused = f; k.kbd = kbd; } W::Exp(x) => { x.focused = f; x.kbd = kbd; } W::Info(b) => { b.close.focused = f; b.close.kbd = kbd; } W::Toggle(t) => { t.focused = f; t.kbd = kbd; } _ => {} }
    }
    fn set_enabled(&mut self, e: bool) { match self { W::Button(b) => b.enabled = e, W::Check(c) => c.enabled = e, W::Text(t) => t.enabled = e, W::Card(k) => k.enabled = e, W::Exp(x) => x.enabled = e, W::Info(b) => b.close.enabled = e, W::Toggle(t) => t.enabled = e, _ => {} } }
    fn animating(&self, now: f64) -> bool { match self { W::Button(b) => b.animating(now), W::Check(c) => c.animating(now), W::Card(k) => k.animating(now), W::Exp(x) => x.animating(now), W::Ring(r) => r.animating(now), W::Info(b) => b.close.animating(now), W::Toggle(t) => t.animating(now), _ => false } }
    /// 命中测试：InfoBar 只有关闭按钮可交互，其余控件按矩形
    fn hit(&self, x: f32, y: f32) -> bool { match self { W::Info(b) => b.hit(x, y), w => w.rect().contains(x, y) } }
    fn vis(&self, v: &mut V, cx: &Ctx) {
        match self { W::Label(l) => l.vis(v), W::Button(b) => b.vis(v, cx.now), W::Check(c) => c.vis(v, cx.now), W::Text(t) => t.vis(v, cx), W::Card(k) => k.vis(v, cx.now),
                     W::Exp(x) => x.vis(v, cx.now), W::Ring(r) => r.vis(v, cx.now), W::Info(b) => b.vis(v, cx.now), W::Toggle(t) => t.vis(v, cx.now) }
    }
    /// 绘制范围：控件矩形外扩 4 DIP（焦点框在外 3 DIP）
    fn bounds(&self) -> Rect { crate::vis::inflate(self.rect(), 4.0) }
    fn input(&mut self, e: &Input, cx: &Ctx, host: &Host) -> bool {
        match self { W::Button(b) => b.input(e), W::Check(c) => c.input(e), W::Text(t) => t.input(e, cx, host), W::Card(k) => k.input(e), W::Exp(x) => x.input(e, cx), W::Info(b) => b.input(e), W::Toggle(t) => t.input(e, cx), _ => false }
    }
}

pub struct Scene { pub items: Vec<Item>, pub pages: Vec<Page>, pub page: usize, building: usize, pub skip_rings: bool, ring_now: f64, pub nav: NavView, pub theme: Theme, pub follow_system: bool, pub system_theme: Theme, pub palettes: Vec<Palette>, pub pal: usize, pub focus: Option<usize>, capture: Option<usize>, nav_capture: bool, pub host: Host, pub size: (f32, f32), info: Vec<usize>, pub mica_on: bool, pub dialog: Option<Dialog>, dlg_req: bool, prev_focus: Option<usize>,
    /// 局部重绘：上次各场景项 / 导航栏 / 对话框的指纹与区域
    prev: Vec<Option<(u64, Rect)>>, prev_nav: Option<crate::nav::NavDamage>, prev_dlg: Option<u64>, force_full: bool,
    /// Expander 内容区离屏层（按场景项缓存，跨帧复用）
    exp_layers: crate::text::FxMap<usize, Canvas>, exp_keys: crate::text::FxMap<usize, u64>,
    /// 窗格开合动画期间冻结的内容区图像（整窗大小，按最终排版绘制）与其指纹；上一次的内容指纹
    frozen: Option<(Canvas, u64)>, last_ck: Option<u64>,
    /// 页面 ScrollViewer：滚动偏移、内容尺寸、视口（页眉之下的内容区）、两条滚动条、页面层（视口大小，裁剪页面控件）
    pub scroll: (f32, f32), pub extent: (f32, f32), pub viewport: Rect, pub vbar: ScrollBar, pub hbar: ScrollBar, page_layer: Option<Canvas>, scroll_page: usize, fresh: bool, bars_until: f64, prev_bars: (u64, u64) }

fn theme_text(t: Theme) -> String { format!("Theme: {}", if t == Theme::Light { "Light" } else { "Dark" }) }

impl Scene {
    pub fn new(info: &[String], mica_available: bool, mica_on: bool, palettes: Vec<Palette>, theme: Theme) -> Scene {
        // 菜单条目图标为 SymbolIcon 码位（dxaml/xcp/components/metadata/inc/EnumValueTable.g.h satSymbol）：
        // Play 57602、Accept 57611、Font 57733、Page2 57696、List 57676、Message 57695、Sync 57623、Important 57713
        // （绘制时再经 CSymbolIcon::ConvertSymbolValueToGlyph 换成实际码位，icon.cpp:461）
        let menu: [(&'static str, char); 9] = [("Button", '\u{E102}'), ("CheckBox", '\u{E10B}'), ("TextBox", '\u{E185}'), ("SettingsCard", '\u{E160}'), ("Expander", '\u{E14C}'), ("ContentDialog", '\u{E15F}'), ("ProgressRing", '\u{E117}'), ("InfoBar", '\u{E171}'), ("ToggleSwitch", '\u{E13C}')];
        let nav = NavView::new(menu.iter().map(|(t, g)| NavItem::new(t, Some(*g))).collect(), vec![NavItem::settings()]);
        let mut pages: Vec<Page> = menu.iter().map(|(t, _)| Page { title: t, rows: Vec::new() }).collect();
        pages.push(Page { title: "Settings", rows: Vec::new() });
        let mut s = Scene { items: Vec::new(), pages, page: 0, building: 0, skip_rings: false, ring_now: 0.0, nav, theme, follow_system: false, system_theme: theme, palettes, pal: 0, focus: None, capture: None, nav_capture: false, host: Host::none(), size: (0.0, 0.0), info: Vec::new(), dialog: None, dlg_req: false, prev_focus: None, mica_on, prev: Vec::new(), prev_nav: None, prev_dlg: None, force_full: true, exp_layers: Default::default(), exp_keys: Default::default(), frozen: None, last_ck: None, scroll: (0.0, 0.0), extent: (0.0, 0.0), viewport: Rect::default(), vbar: ScrollBar::new(true), hbar: ScrollBar::new(false), page_layer: None, scroll_page: 0, fresh: true, bars_until: 0.0, prev_bars: (0, 0) };
        // —— Button
        s.building = 0;
        let b1 = s.add("b1", true, W::Button(Button::new("Standard XAML button")));
        let b2 = s.add("b2", true, W::Button(Button::new("Button")));
        let mut b3 = Button::new("Disabled button");
        b3.enabled = false;
        let b3 = s.add("b3", true, W::Button(b3));
        s.row(0.0, vec![b1, b2, b3]);
        let a1 = s.add("a1", true, W::Button(Button::accent("Accent button")));
        let mut a2 = Button::accent("Disabled accent button");
        a2.enabled = false;
        let a2 = s.add("a2", true, W::Button(a2));
        s.row(GAP, vec![a1, a2]);
        // —— CheckBox
        s.building = 1;
        let c1 = s.add("c1", true, W::Check(CheckBox::new("Two-state CheckBox", false)));
        let c2 = s.add("c2", true, W::Check(CheckBox::new("Three-state CheckBox", true)));
        s.row(0.0, vec![c1, c2]);
        let mut row = Vec::new();
        for (id, label, st) in [("c3", "Disabled unchecked", Some(false)), ("c4", "Disabled checked", Some(true)), ("c5", "Disabled indeterminate", None)] {
            let mut c = CheckBox::new(label, true);
            c.checked = st;
            c.enabled = false;
            row.push(s.add(id, true, W::Check(c)));
        }
        s.row(0.0, row);
        // —— TextBox
        s.building = 2;
        let t1 = s.add("t1", true, W::Text(TextBox::new("Name", Some("Enter your name:"), "", 300.0)));
        s.row(0.0, vec![t1]);
        let t2 = s.add("t2", true, W::Text(TextBox::new("Placeholder", None, "Hello, Fluent RS", 300.0)));
        let mut t3 = TextBox::new("Placeholder", None, "Disabled TextBox", 300.0);
        t3.enabled = false;
        let t3 = s.add("t3", true, W::Text(t3));
        s.row(GAP, vec![t2, t3]);
        // 彩色 emoji：由系统 Segoe UI Emoji 的 COLR 彩色图层绘制（无此字体时显示缺字方框）
        let t4 = s.add("t4", true, W::Text(TextBox::new("Emoji", Some("Color emoji (Segoe UI Emoji):"), "Fluent RS \u{1F600}\u{1F389}\u{1F44D}\u{1F3FD}\u{2764}\u{FE0F}\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}", 300.0)));
        s.row(GAP, vec![t4]);
        // —— SettingsCard（Windows Community Toolkit）
        s.building = 3;
        let k1 = s.add("k1", true, W::Card(SettingsCard::new("This is a Header", "This is a Description", Some('\u{E713}'), CARD_W)));
        let k1c = s.add("k1c", true, W::Button(Button::new("Button")));
        if let W::Card(k) = &mut s.items[k1].w { k.child = Some(k1c); }
        s.row(0.0, vec![k1]);
        let mut k2 = SettingsCard::new("Clickable SettingsCard", "Opens a ContentDialog", Some('\u{E8A7}'), CARD_W);
        k2.clickable = true;
        let k2 = s.add("card_dialog", true, W::Card(k2));
        s.row(CARD_GAP, vec![k2]);
        let mut k3 = SettingsCard::new("Disabled SettingsCard", "This is a Description", Some('\u{E713}'), CARD_W);
        k3.enabled = false;
        let k3 = s.add("k3", true, W::Card(k3));
        let mut c = CheckBox::new("Option", false);
        c.enabled = false;
        let k3c = s.add("k3c", true, W::Check(c));
        if let W::Card(k) = &mut s.items[k3].w { k.child = Some(k3c); }
        s.row(CARD_GAP, vec![k3]);
        // —— Expander（WinUI）+ SettingsExpander（Windows Community Toolkit）
        s.building = 4;
        let e1 = s.add("e1", true, W::Exp(Expander::new("This text is in the header", "This is in the content", CARD_W, false)));
        s.row(0.0, vec![e1]);
        let e2 = s.add("e2", true, W::Exp(Expander::new("Expanded Expander", "This is in the content", CARD_W, true)));
        s.row(CARD_GAP, vec![e2]);
        let mut e3 = Expander::new("Disabled Expander", "This is in the content", CARD_W, false);
        e3.enabled = false;
        let e3 = s.add("e3", true, W::Exp(e3));
        s.row(CARD_GAP, vec![e3]);
        let h = s.add("h_sexp", false, W::Label(Label::new("SettingsExpander", &tokens::STYLE_TEXT_SUBTITLE, "TextFillColorPrimaryBrush")));
        s.row(SEC, vec![h]);
        let xi = s.add("sx", true, W::Exp(Expander::settings(CARD_W, false)));
        let mut hc = SettingsCard::new("SettingsExpander", "The SettingsExpander has the same properties as a SettingsCard", Some('\u{E713}'), CARD_W);
        hc.local = crate::expander::SE_HEADER_CARD_LOCAL;
        let hci = s.add_owned("sx_header", W::Card(hc), xi, false);
        let mut c1 = SettingsCard::new("A basic SettingsCard within a SettingsExpander", "", None, CARD_W);
        c1.style = &tokens::STYLE_SETTINGS_EXPANDER_ITEM;
        let c1 = s.add_owned("sx_i1", W::Card(c1), xi, true);
        let c1c = s.add_owned("sx_i1c", W::Button(Button::new("Button")), xi, true);
        if let W::Card(k) = &mut s.items[c1].w { k.child = Some(c1c); }
        let mut c2 = SettingsCard::new("SettingsCard with a CheckBox", "Items use DefaultSettingsExpanderItemStyle", None, CARD_W);
        c2.style = &tokens::STYLE_SETTINGS_EXPANDER_ITEM;
        let c2 = s.add_owned("sx_i2", W::Card(c2), xi, true);
        let c2c = s.add_owned("sx_i2c", W::Check(CheckBox::new("Option", false)), xi, true);
        if let W::Card(k) = &mut s.items[c2].w { k.child = Some(c2c); }
        let mut c3 = SettingsCard::new("This item can be clicked", "ClickableSettingsExpanderItemStyle", None, CARD_W);
        c3.style = &tokens::STYLE_SETTINGS_EXPANDER_ITEM_CLICKABLE;
        c3.clickable = true;
        let c3 = s.add_owned("sx_i3", W::Card(c3), xi, true);
        if let W::Exp(e) = &mut s.items[xi].w { e.header_card = Some(hci); e.items = vec![c1, c2, c3]; }
        s.row(GAP, vec![xi]);
        // —— ContentDialog（模态）
        s.building = 5;
        let d1 = s.add("show_dialog", true, W::Button(Button::new("Show ContentDialog")));
        let d2 = s.add("dlg_result", false, W::Label(Label::new("Result: (none)", &tokens::STYLE_TEXT_BODY, "TextFillColorSecondaryBrush")));
        s.row(0.0, vec![d1, d2]);
        // —— ProgressRing：不确定（三种尺寸，IsActive 可切换）+ 确定（Value 可加减）
        s.building = 6;
        let r1 = s.add("ring1", true, W::Ring(ProgressRing::new(true)));
        let mut r16 = ProgressRing::new(true);
        r16.size = Some(16.0);
        let r16 = s.add("ring16", true, W::Ring(r16));
        let mut r48 = ProgressRing::new(true);
        r48.size = Some(48.0);
        let r48 = s.add("ring48", true, W::Ring(r48));
        let mut ac = CheckBox::new("IsActive", false);
        ac.checked = Some(true);
        let ac = s.add("ring_active", true, W::Check(ac));
        s.row(0.0, vec![r16, r1, r48, ac]);
        let mut rd = ProgressRing::new(false);
        rd.set_value(70.0, 0.0, false);
        let rd = s.add("ring_det", true, W::Ring(rd));
        let bm = s.add("ring_minus", true, W::Button(Button::new("Value - 10")));
        let bp = s.add("ring_plus", true, W::Button(Button::new("Value + 10")));
        let lv = s.add("ring_value", false, W::Label(Label::new("Value: 70", &tokens::STYLE_TEXT_BODY, "TextFillColorSecondaryBrush")));
        s.row(SEC, vec![rd, bm, bp, lv]);
        // —— InfoBar：文案取自 WinUI-Gallery@6da9e3ab Samples/InfoBar/InfoBarPage.xaml:23-28、56-59、102-108 与 InfoBarPage.xaml.cs:43、49、63-64
        s.building = 7;
        let msg = "Essential app message for your users to be informed of, acknowledge, or take action on.";
        let mut row = Vec::new();
        for (id, sev) in [("ib_informational", Severity::Informational), ("ib_success", Severity::Success)] { row.push(s.add(id, true, W::Info(InfoBar::new("Title", msg, sev, IB_W)))); }
        s.row(0.0, row);
        let mut row = Vec::new();
        for (id, sev) in [("ib_warning", Severity::Warning), ("ib_error", Severity::Error)] { row.push(s.add(id, true, W::Info(InfoBar::new("Title", msg, sev, IB_W)))); }
        s.row(GAP, row);
        // 选项行放在示例 2、3 之上：切换为长消息时 InfoBar 变高，不会把选项挤出窗口
        let mut o1 = CheckBox::new("Is Open", false);
        o1.checked = Some(true);
        let o1 = s.add("ib_open", true, W::Check(o1));
        let o2 = s.add("ib_msg", true, W::Button(Button::new("Message Length: Short")));
        let o3 = s.add("ib_act", true, W::Button(Button::new("Action Button: Button")));
        let mut o4 = CheckBox::new("Is Icon Visible", false);
        o4.checked = Some(true);
        let o4 = s.add("ib_icon", true, W::Check(o4));
        let mut o5 = CheckBox::new("Is Closable", false);
        o5.checked = Some(true);
        let o5 = s.add("ib_closable", true, W::Check(o5));
        s.row(SEC, vec![o1, o2, o3, o4, o5]);
        // 示例 2：消息长短可切换 + ActionButton（Button "Action"）；ActionButton 先于 InfoBar 加入，Tab 顺序与模板一致（操作按钮在关闭按钮之前）
        let act = s.add("ib_action_button", true, W::Button(Button::new("Action")));
        let mut ib2 = InfoBar::new("Title", IB_SHORT, Severity::Informational, IB_W);
        ib2.action = Some(act);
        let ib2 = s.add("ib_long", true, W::Info(ib2));
        s.items[act].owner = Some(ib2);
        // 示例 3：IsIconVisible / IsClosable 开关
        let ib3 = s.add("ib_options", true, W::Info(InfoBar::new("Title", msg, Severity::Informational, IB_W)));
        s.row(GAP, vec![ib2, ib3]);
        // —— ToggleSwitch（导航图标 Symbol.Switch 0xE13C → 0xE8AB，icon.cpp:635）：默认、带标题与自定义开 / 关文字、禁用（关 / 开）
        s.building = 8;
        let a1 = s.add("ts1", true, W::Toggle(ToggleSwitch::new(None, false)));
        s.row(0.0, vec![a1]);
        let mut t2 = ToggleSwitch::new(Some("Toggle work"), true);
        t2.on_text = "Working".into();
        t2.off_text = "Do work".into();
        let a2 = s.add("ts2", true, W::Toggle(t2));
        s.row(SEC, vec![a2]);
        let mut t3 = ToggleSwitch::new(None, false); t3.enabled = false;
        let mut t4 = ToggleSwitch::new(None, true); t4.enabled = false;
        let a3 = s.add("ts3", false, W::Toggle(t3));
        let a4 = s.add("ts4", false, W::Toggle(t4));
        s.row(SEC, vec![a3, a4]);
        // —— Settings（页脚）：主题 / 强调色 / Mica / 禁用示例 + 关于
        s.building = s.pages.len() - 1;
        let acc = format!("Accent: {}", s.palettes[0].name);
        let a = s.add("theme", false, W::Button(Button::new(&theme_text(theme))));
        let b = s.add("accent", false, W::Button(Button::new(&acc)));
        let mut mc = CheckBox::new("Mica backdrop", false);
        mc.checked = Some(mica_on && mica_available);
        mc.enabled = mica_available;
        let c = s.add("mica", false, W::Check(mc));
        let d = s.add("disable", false, W::Check(CheckBox::new("Disable samples", false)));
        s.row(0.0, vec![a, b, c, d]);
        let h = s.add("h_about", false, W::Label(Label::new("About", &tokens::STYLE_TEXT_SUBTITLE, "TextFillColorPrimaryBrush")));
        s.row(SEC, vec![h]);
        let sub = format!("Fluent RS —— styles, states and animations generated from microsoft-ui-xaml@{}", &tokens::UPSTREAM_COMMIT[..7]);
        let t = s.add("subtitle", false, W::Label(Label::new(&sub, &tokens::STYLE_TEXT_CAPTION, "TextFillColorSecondaryBrush")));
        s.row(GAP, vec![t]);
        for line in info {
            let i = s.add("info", false, W::Label(Label::new(line, &tokens::STYLE_TEXT_CAPTION, "TextFillColorSecondaryBrush")));
            s.info.push(i);
            s.row(2.0, vec![i]);
        }
        s
    }
    fn row(&mut self, gap: f32, ids: Vec<usize>) { let p = self.building; self.pages[p].rows.push((gap, ids)); }
    fn add(&mut self, id: &'static str, sample: bool, w: W) -> usize {
        let base_enabled = w.is_enabled();
        self.items.push(Item { id, sample, base_enabled, w, owner: None, in_content: false, page: self.building });
        self.items.len() - 1
    }
    /// 由 Expander/SettingsExpander 承载的场景项（头部卡片或内容区条目及其子控件）
    fn add_owned(&mut self, id: &'static str, w: W, owner: usize, in_content: bool) -> usize {
        let i = self.add(id, true, w);
        self.items[i].owner = Some(owner);
        self.items[i].in_content = in_content;
        i
    }
    /// 内容区条目在所属 Expander 折叠时不可见、不参与输入与 Tab 导航
    fn hidden(&self, i: usize) -> bool {
        if self.items[i].page != self.page { return true; }
        if let W::Info(b) = &self.items[i].w { if !b.open { return true; } }
        match self.items[i].owner {
            Some(o) if self.items[i].in_content => !matches!(&self.items[o].w, W::Exp(e) if e.expanded),
            // InfoBar 的 ActionButton：InfoBar 关闭或未设置该按钮时不可见
            Some(o) => match &self.items[o].w { W::Info(b) => !b.open || b.action != Some(i), _ => false },
            None => false,
        }
    }
    fn layout_card(&mut self, ci: usize, x: f32, y: f32, w: f32, cx: &Ctx) -> f32 {
        let child = if let W::Card(k) = &mut self.items[ci].w { k.width = w; k.child } else { None };
        if let Some(cc) = child { let cs = self.items[cc].w.measure(cx); if let W::Card(k) = &mut self.items[ci].w { k.child_size = Some(cs); } }
        let (_, h) = self.items[ci].w.measure(cx);
        self.items[ci].w.set_rect(Rect::new(x, y, w, h));
        if let (Some(cc), W::Card(k)) = (child, &self.items[ci].w) { let r = k.child_rect(cx); self.items[cc].w.set_rect(r); }
        h
    }
    /// SettingsExpander 布局：头部卡片放在头部 ToggleButtonGrid 边框内的第 0 列（第 1 列为箭头区），条目卡片在内容区自上而下堆叠（StackLayout Vertical）
    fn layout_exp(&mut self, i: usize, x: f32, y: f32, cx: &Ctx) -> (f32, f32) {
        let s = cx.scale;
        let (hc, its, w, chev_w, hbt, cbt) = match &self.items[i].w { W::Exp(e) => (e.header_card, e.items.clone(), e.width, e.chevron_col_w(cx), e.header_border(cx), e.content_border(cx)), _ => return (0.0, 0.0) };
        let cw = w - hbt[0] - hbt[2] - chev_w;
        let hh = match hc { Some(ci) => self.layout_card(ci, x + hbt[0], y + hbt[1], cw, cx) + hbt[1] + hbt[3], None => 0.0 };
        if let W::Exp(e) = &mut self.items[i].w { e.hdr_h = hc.map(|_| hh); }
        let header_h = match &self.items[i].w { W::Exp(e) => e.header_h(cx), _ => 0.0 };
        if let Some(ci) = hc { if header_h > hh { self.layout_card(ci, x + hbt[0], lr(y + hbt[1] + (header_h - hh) * 0.5, s), cw, cx); } }
        let mut iy = y + header_h + cbt[1];
        for &ii in &its { let h = self.layout_card(ii, x + cbt[0], lr(iy, s), w - cbt[0] - cbt[2], cx); iy += h; }
        let ch = iy - (y + header_h) + cbt[3];
        if let W::Exp(e) = &mut self.items[i].w { e.cnt_h = Some(ch); }
        let (ew, eh) = self.items[i].w.measure(cx);
        self.items[i].w.set_rect(Rect::new(x, y, ew, eh));
        (ew, eh)
    }
    fn paint_card_tree(&mut self, ci: usize, cv: &mut Canvas, cx: &Ctx) {
        self.items[ci].w.paint(cv, cx);
        let child = if let W::Card(k) = &self.items[ci].w { k.child } else { None };
        if let Some(c) = child { self.items[c].w.paint(cv, cx); }
    }
    /// SettingsExpander 绘制：内容层（裁剪到第 1 行、整体 TranslateY）→ 头部背景 → 头部卡片 → 箭头与焦点框
    fn paint_exp(&mut self, i: usize, cv: &mut Canvas, cx: &Ctx) {
        let s = cx.scale;
        let (lay, hc, its) = match &self.items[i].w { W::Exp(e) => (e.content_layer(cx), e.header_card, e.items.clone()), _ => return };
        if let Some((clip, ty)) = lay {
            // 内容区离屏层跨帧复用；局部重绘时只清除、重画、合成区域那一块（锚点与整窗绘制相同 → 结果逐位一致）
            let rg = crate::vis::canvas_region(cv);
            if crate::vis::intersects(clip, rg) {
                let (cw, ch) = ((clip.w * s).round().max(1.0) as u32, (clip.h * s).round().max(1.0) as u32);
                let (mut lc, reused) = match self.exp_layers.remove(&i) { Some(c) if c.pm.width() == cw && c.pm.height() == ch && c.scale == s => (c, true), _ => (Canvas::new(cw, ch, s), false) };
                // 内容层按未平移的位置绘制并缓存（指纹不变就不重画）；TranslateY 取整像素后在合成时平移，并裁剪到内容区
                let ek = {
                    let mut v = V::default();
                    v.r(clip).f(s).u(cx.res.theme as u64).u(self.pal as u64);
                    for &ii in &its { self.items[ii].w.vis(&mut v, cx); if let W::Card(k) = &self.items[ii].w { if let Some(c) = k.child { self.items[c].w.vis(&mut v, cx); } } }
                    v.key()
                };
                let (x0, y0) = ((clip.x * s).round() as i32, (clip.y * s).round() as i32);
                if !(reused && self.exp_keys.get(&i) == Some(&ek)) {
                    lc.off = (x0 as f32, y0 as f32);
                    lc.region = None;
                    lc.clear_region(0);
                    if let W::Exp(e) = &self.items[i].w { e.paint_content_bg(&mut lc, cx, clip); }
                    for ii in its { self.paint_card_tree(ii, &mut lc, cx); }
                    self.exp_keys.insert(i, ek);
                }
                let ty_px = (ty * s).round() as i32;
                let (ox, oy) = (cv.off.0 as i32, cv.off.1 as i32);
                cv.composite_aligned_in(&lc, x0 - ox, y0 + ty_px - oy, (cw, ch), Some((x0 - ox, y0 - oy, x0 - ox + cw as i32, y0 - oy + ch as i32)));
                self.exp_layers.insert(i, lc);
            }
        }
        if let W::Exp(e) = &mut self.items[i].w { e.paint_header(cv, cx); }
        if let Some(hc) = hc { self.paint_card_tree(hc, cv, cx); }
        if let W::Exp(e) = &mut self.items[i].w { e.paint_chevron(cv, cx); }
    }
    pub fn palette(&self) -> Palette { self.palettes[self.pal] }
    fn theme_label(&self) -> String {
        let n = |t: Theme| if t == Theme::Light { "Light" } else { "Dark" };
        if self.follow_system { format!("Theme: System ({})", n(self.theme)) } else { format!("Theme: {}", n(self.theme)) }
    }
    fn relabel_theme(&mut self) {
        let t = self.theme_label();
        for it in self.items.iter_mut() { if it.id == "theme" { if let W::Button(b) = &mut it.w { b.text = t.clone(); } } }
    }
    /// 跟随系统深浅色（系统设置变化时由平台层调用）。
    pub fn set_follow_system(&mut self, follow: bool, sys: Theme) { self.follow_system = follow; self.system_theme = sys; if follow { self.theme = sys; } self.relabel_theme(); }
    pub fn system_theme_changed(&mut self, sys: Theme) { self.system_theme = sys; if self.follow_system { self.theme = sys; } self.relabel_theme(); }
    pub fn replace_palette(&mut self, p: Palette) {
        if let Some(i) = self.palettes.iter().position(|x| x.name == p.name) { self.palettes[i] = p; } else { self.palettes.insert(0, p); }
        let t = format!("Accent: {}", self.palettes[self.pal].name);
        for it in self.items.iter_mut() { if it.id == "accent" { if let W::Button(b) = &mut it.w { b.text = t.clone(); } } }
    }
    pub fn set_info(&mut self, lines: &[String]) {
        for (k, &i) in self.info.iter().enumerate() {
            if let (Some(t), W::Label(l)) = (lines.get(k), &mut self.items[i].w) { if l.text != *t { l.text = t.clone(); } }
        }
    }
    /// 页面排版：行自上而下、行内自左向右（演示排版）；返回页面占用的 (宽, 高)，均含页边距
    fn arrange_page(&mut self, p: usize, ox: f32, oy: f32, cx: &Ctx) -> (f32, f32) {
        let s = cx.scale;
        let rows = std::mem::take(&mut self.pages[p].rows);
        let mut y = oy + MY;
        let mut maxw: f32 = 0.0;
        for (gap, ids) in rows.iter() {
            let y0 = y;
            y += gap;
            let mut x = ox + MX;
            let mut rh: f32 = 0.0;
            for &i in ids {
                if matches!(&self.items[i].w, W::Exp(e) if e.owns_children()) {
                    let (w, h) = self.layout_exp(i, lr(x, s), lr(y, s), cx);
                    x += w + GAP;
                    rh = rh.max(h);
                    continue;
                }
                let act = match &self.items[i].w { W::Info(b) if b.open => b.action, _ => None };
                let asz = act.map(|a| self.items[a].w.measure(cx));
                if let W::Info(b) = &mut self.items[i].w { b.action_size = asz; }
                let child = if let W::Card(k) = &self.items[i].w { k.child } else { None };
                if let Some(ci) = child {
                    let cs = self.items[ci].w.measure(cx);
                    if let W::Card(k) = &mut self.items[i].w { k.child_size = Some(cs); }
                }
                let (w, h) = self.items[i].w.measure(cx);
                self.items[i].w.set_rect(Rect::new(lr(x, s), lr(y, s), w, h));
                if let (Some(ci), W::Card(k)) = (child, &self.items[i].w) { let r = k.child_rect(cx); self.items[ci].w.set_rect(r); }
                if let (Some(a), W::Info(b)) = (act, &self.items[i].w) { if let Some(r) = b.action_rect { self.items[a].w.set_rect(r); } }
                if w > 0.0 { x += w + GAP; }
                rh = rh.max(h);
            }
            maxw = maxw.max(x - GAP - ox);
            // 整行都是已关闭（Collapsed）的 InfoBar：不占位，也不留行距
            if rh == 0.0 && !ids.is_empty() { y = y0; }
            y += rh;
        }
        self.pages[p].rows = rows;
        (maxw + MX, y - oy + MY)
    }
    /// 演示窗口初始尺寸：Expanded（窗格打开）时容纳最大的页面，且宽度不小于 ExpandedModeThresholdWidth
    pub fn layout(&mut self, cx: &Ctx) {
        let (mut w, mut h) = (0.0f32, 0.0f32);
        for p in 0..self.pages.len() { let (pw, ph) = self.arrange_page(p, 0.0, 0.0, cx); w = w.max(pw); h = h.max(ph); }
        let (left, top) = self.nav.expanded_origin(cx);
        self.size = ((left + w).max(EXPANDED_MODE_THRESHOLD), top + h);
    }
    /// 按实际窗口尺寸排版 NavigationView 与当前页
    pub fn arrange(&mut self, cx: &Ctx, win: (f32, f32)) {
        self.nav.header = self.pages[self.page].title.to_string();
        self.nav.layout(cx, win);
        let (ox, oy) = self.nav.page_origin(cx);
        let p = self.page;
        if self.scroll_page != p { self.scroll = (0.0, 0.0); self.scroll_page = p; self.fresh = true; }
        // 页面放在 ScrollViewer 里（WinUI-Gallery 的页面即如此）：视口 = 页眉之下的内容区；内容超出视口时出现滚动条（Auto）
        self.viewport = Rect::new(ox, oy, (win.0 - ox).max(0.0), (win.1 - oy).max(0.0));
        let ext = self.arrange_page(p, ox - self.scroll.0, oy - self.scroll.1, cx);
        let mx = ((ext.0 - self.viewport.w).max(0.0), (ext.1 - self.viewport.h).max(0.0));
        let cl = (self.scroll.0.clamp(0.0, mx.0), self.scroll.1.clamp(0.0, mx.1));
        if cl != self.scroll { self.scroll = cl; self.arrange_page(p, ox - cl.0, oy - cl.1, cx); }
        self.extent = ext;
        let size = cx.res.num("ScrollBarSize").unwrap_or(0.0);
        let (hv, vv) = (ext.0 > self.viewport.w + 0.5, ext.1 > self.viewport.h + 0.5);
        let vp = self.viewport;
        self.vbar.visible = vv; self.vbar.viewport = vp.h; self.vbar.extent = ext.1; self.vbar.offset = self.scroll.1;
        self.vbar.rect = Rect::new(vp.right() - size, vp.y, size, (vp.h - if hv { size } else { 0.0 }).max(0.0));
        self.hbar.visible = hv; self.hbar.viewport = vp.w; self.hbar.extent = ext.0; self.hbar.offset = self.scroll.0;
        self.hbar.rect = Rect::new(vp.x, vp.bottom() - size, (vp.w - if vv { size } else { 0.0 }).max(0.0), size);
        self.bars_until = self.vbar.busy_until(cx).max(self.hbar.busy_until(cx));
    }
    pub fn paint(&mut self, cv: &mut Canvas, cx: &Ctx, transparent: bool) {
        let win = (cv.pm.width() as f32 / cx.scale, cv.pm.height() as f32 / cx.scale);
        self.arrange(cx, win);
        self.paint_region(cv, cx, transparent, win);
    }
    /// 内容区（ContentGrid 背景、页眉、当前页控件）——正常绘制与冻结图共用
    fn paint_content_items(&mut self, cv: &mut Canvas, cx: &Ctx, reg: Rect) {
        self.nav.paint_content(cv, cx);
        // 页面层（视口大小，跨帧复用）：页面控件画在层里，层的边界即 ScrollViewer 视口的裁剪；局部重绘时只清除、重画、合成区域那一块
        let s = cx.scale;
        let vp = self.viewport;
        if vp.w > 0.0 && vp.h > 0.0 && intersects(reg, vp) {
            let x0 = reg.x.max(vp.x); let y0 = reg.y.max(vp.y);
            let vreg = Rect::new(x0, y0, (reg.x + reg.w).min(vp.x + vp.w) - x0, (reg.y + reg.h).min(vp.y + vp.h) - y0);
            let (lx, ly) = ((vp.x * s).round(), (vp.y * s).round());
            let (pw, ph) = ((vp.w * s).round().max(1.0) as u32, (vp.h * s).round().max(1.0) as u32);
            let mut lc = match self.page_layer.take() { Some(c) if c.pm.width() == pw && c.pm.height() == ph && c.scale == s => c, _ => Canvas::new(pw, ph, s) };
            lc.off = (lx, ly);
            lc.region = Some(vreg);
            lc.clear_region(0);
            let reg = vreg;
            // 刚切到这一页：控件按最终状态直接绘制（不播放离开期间积压的颜色 / 图标过渡）
            let cxi = Ctx { anim: cx.anim && !self.fresh, ..*cx };
            let cx = &cxi;
        for i in 0..self.items.len() {
            if self.items[i].owner.is_some() || self.items[i].page != self.page { continue; }
            if self.skip_rings && matches!(self.items[i].w, W::Ring(_)) { continue; }
            if !intersects(self.items[i].w.bounds(), reg) { continue; }
            if matches!(&self.items[i].w, W::Exp(e) if e.owns_children()) { self.paint_exp(i, &mut lc, cx); } else { self.items[i].w.paint(&mut lc, cx); }
            // InfoBar 的 ActionButton（模板中位于 InfoBarPanel 内，画在 InfoBar 背景之上）
            let act = match &self.items[i].w { W::Info(b) if b.open => b.action, _ => None };
            if let Some(a) = act { self.items[a].w.paint(&mut lc, cx); }
        }
            lc.region = None;
            let (ox, oy) = (cv.off.0 as i32, cv.off.1 as i32);
            let (ax, ay) = (lx as i32 - ox, ly as i32 - oy);
            cv.composite_aligned_in(&lc, ax, ay, (pw, ph), Some((ax, ay, ax + pw as i32, ay + ph as i32)));
            self.page_layer = Some(lc);
            self.fresh = false;
        }
    }
    /// 内容区指纹：页面、主题、尺寸、页眉、内容区位置与所有可见控件的视觉指纹
    fn content_key(&self, cx: &Ctx, transparent: bool) -> u64 {
        let mut v = V::default();
        v.u(self.page as u64).u(cx.res.theme as u64).u(self.pal as u64).f(cx.scale).f(self.nav.size.0).f(self.nav.size.1).s(&self.nav.header).r(self.nav.content_rect(cx)).b(transparent);
        for i in 0..self.items.len() { if !self.hidden(i) { self.items[i].w.vis(&mut v, cx); } }
        v.key()
    }
    /// 冻结图是否可用；需要时（内容稳定或必须平移）重新截取
    fn frozen_ready(&mut self, cx: &Ctx, transparent: bool, bg: u32, must: bool) -> bool {
        let ck = self.content_key(cx, transparent);
        let stable = self.last_ck == Some(ck);
        self.last_ck = Some(ck);
        let s = cx.scale;
        let (w, h) = ((self.nav.size.0 * s).round().max(1.0) as u32, (self.nav.size.1 * s).round().max(1.0) as u32);
        if let Some((c, k)) = self.frozen.as_ref() { if *k == ck && c.pm.width() == w && c.pm.height() == h && c.scale == s { return true; } }
        if !(must || stable) { return false; }
        let mut c = match self.frozen.take() { Some((c, _)) if c.pm.width() == w && c.pm.height() == h && c.scale == s => c, _ => Canvas::new(w, h, s) };
        c.off = (0.0, 0.0);
        c.region = None;
        c.clear(bg);
        let full = Rect::new(0.0, 0.0, self.nav.size.0, self.nav.size.1);
        self.paint_content_items(&mut c, cx, full);
        self.frozen = Some((c, ck));
        true
    }
    /// 把冻结图按水平位移 shift（像素）复制到画布的区域里；图外部分填背景
    fn blit_frozen(&self, cv: &mut Canvas, shift: i32, bg: u32) {
        let Some((fz, _)) = self.frozen.as_ref() else { return };
        let (x0, y0, x1, y1) = cv.region_px();
        let px = Canvas::px_of(bg);
        let (fw, fh) = (fz.pm.width() as i32, fz.pm.height() as i32);
        let cw = cv.pm.width() as usize;
        let (ox, oy) = (cv.off.0 as i32, cv.off.1 as i32);
        let src = fz.pm.data();
        let dst = cv.pm.data_mut();
        for y in y0..y1 {
            let d0 = (y as usize * cw + x0 as usize) * 4;
            let row = &mut dst[d0..d0 + (x1 - x0) as usize * 4];
            let wy = y as i32 + oy;
            let (sa, sb) = (x0 as i32 + ox - shift, x1 as i32 + ox - shift);
            let (a, b) = (sa.max(0), sb.min(fw));
            if wy < 0 || wy >= fh || b <= a { for p in row.chunks_exact_mut(4) { p.copy_from_slice(&px); } continue; }
            let la = (a - sa) as usize * 4;
            for p in row[..la].chunks_exact_mut(4) { p.copy_from_slice(&px); }
            let so = (wy as usize * fw as usize + a as usize) * 4;
            let n = (b - a) as usize * 4;
            row[la..la + n].copy_from_slice(&src[so..so + n]);
            for p in row[la + n..].chunks_exact_mut(4) { p.copy_from_slice(&px); }
        }
    }
    /// 强制下次 damage() 返回整窗（主题、强调色、背景材质、窗口尺寸变化时由平台层调用）
    pub fn invalidate_all(&mut self) { self.force_full = true; self.nav.invalidate(); self.frozen = None; self.exp_keys.clear(); }
    /// 计算自上次调用以来需要重绘的区域：先排版，再逐项比较视觉指纹；外观没变 → 空（不画、不呈现）。
    pub fn damage(&mut self, cx: &Ctx, win: (f32, f32)) -> Damage {
        self.arrange(cx, win);
        let n = self.items.len();
        let mut full = std::mem::take(&mut self.force_full);
        if self.prev.len() != n { self.prev = vec![None; n]; full = true; }
        let mut rects: Vec<Rect> = Vec::new();
        for i in 0..n {
            let cur = if self.hidden(i) { None } else { let mut v = V::default(); self.items[i].w.vis(&mut v, cx); Some((v.key(), self.items[i].w.bounds())) };
            if cur != self.prev[i] {
                if let Some((_, r)) = self.prev[i] { rects.push(r); }
                if let Some((_, r)) = cur { rects.push(r); }
                self.prev[i] = cur;
            }
        }
        let nd = self.nav.damage_info(cx);
        match self.prev_nav.take() {
            None => full = true,
            Some(p) => {
                // 模式 / 开合 / 尺寸 / 页眉 / 选中项变化：整窗一次
                if p.layout != nd.layout || p.parts.len() != nd.parts.len() { full = true; }
                // 窗口尺寸变化（同一导航模式）：控件位置不随窗口变，只需重绘右侧、下方的边缘条（内容区 / 窗格背景的边缘与边框在那里），
                // 位置变化的部件（如贴底的设置项）由下面的指纹比较补上；新露出的区域由系统的 WM_PAINT 要求重画。
                if p.size != nd.size {
                    let ((ow, oh), (nw, nh)) = (p.size, nd.size);
                    let m = 24.0;
                    rects.push(Rect::new(ow.min(nw) - m, 0.0, ow.max(nw) - ow.min(nw) + m, oh.max(nh)));
                    rects.push(Rect::new(0.0, oh.min(nh) - m, ow.max(nw), oh.max(nh) - oh.min(nh) + m));
                }
                // 窗格动画：浮层（紧凑 / 最小）时内容不动，只重绘窗格覆盖的竖条；展开模式内容随之平移 → 整窗
                if nd.pane_anim || p.pane_anim {
                    if nd.content_moves || p.content_moves || self.nav.mode == crate::nav::Mode::Expanded { full = true; }
                    // 紧凑模式：窗格不平移、只有裁剪宽度在变 → 只有新旧裁剪边界之间那一条会变
                    else if self.nav.mode == crate::nav::Mode::Compact { let (a, b) = (p.extent.min(nd.extent), p.extent.max(nd.extent)); rects.push(Rect::new(a - 2.0, 0.0, b - a + 4.0, win.1)); }
                    else { rects.push(Rect::new(0.0, 0.0, p.extent.max(nd.extent), win.1)); }
                }
                if nd.ind_anim || p.ind_anim { rects.push(nd.ind_strip); rects.push(p.ind_strip); }
                for (a, b) in nd.parts.iter().zip(p.parts.iter()) { if a.0 != b.0 || a.1 != b.1 { rects.push(a.1); rects.push(b.1); } }
            }
        }
        self.prev_nav = Some(nd);
        let bk = |b: &ScrollBar| { let mut v = V::default(); b.vis(&mut v, cx); v.key() };
        let bars = (bk(&self.vbar), bk(&self.hbar));
        if bars.0 != self.prev_bars.0 { rects.push(crate::vis::inflate(self.vbar.rect, 2.0)); }
        if bars.1 != self.prev_bars.1 { rects.push(crate::vis::inflate(self.hbar.rect, 2.0)); }
        self.prev_bars = bars;
        let dk = self.dialog.as_ref().map(|d| { let mut v = V::default(); d.vis(&mut v, cx.now); v.key() });
        if dk != self.prev_dlg {
            // 出现 / 消失或动画中：整窗；静止时只是按钮状态变了：只重绘面板
            match (&self.dialog, self.prev_dlg) {
                (Some(d), Some(_)) if !d.animating(cx.now) => rects.push(crate::vis::inflate(d.panel, 4.0)),
                _ => full = true,
            }
        }
        self.prev_dlg = dk;
        if full { return Damage { full: true, rects: Vec::new() }; }
        let rects = crate::vis::merge(rects);
        let area: f32 = rects.iter().map(|r| r.w * r.h).sum();
        if area > win.0 * win.1 * 0.6 { return Damage { full: true, rects: Vec::new() }; }
        Damage { full: false, rects }
    }
    /// 只绘制画布覆盖的区域（cv.off 为其左上角像素坐标；整窗绘制时即整窗）；与区域不相交的控件跳过。
    pub fn paint_region(&mut self, cv: &mut Canvas, cx: &Ctx, transparent: bool, win: (f32, f32)) {
        let reg = crate::vis::canvas_region(cv);
        let bg = if transparent { 0 } else { cx.res.brush("ApplicationPageBackgroundThemeBrush").and_then(|b| b.solid()).unwrap_or(0) };
        // 窗格开合动画期间内容区不变（展开模式下只整体平移）：冻结成整窗图，每帧按位移复制；否则正常绘制
        let shift = self.nav.content_shift_px(cx);
        // 对话框弹出 / 关闭动画期间同样冻结（对话框之下的内容不变）
        let dlg_anim = self.dialog.as_ref().map(|d| d.animating(cx.now)).unwrap_or(false);
        let use_frozen = (self.nav.pane_animating(cx) || dlg_anim) && self.frozen_ready(cx, transparent, bg, shift != 0);
        if use_frozen { self.blit_frozen(cv, shift, bg); } else {
            if cv.region.is_some() { cv.clear_region(bg); } else { cv.clear(bg); }
            self.paint_content_items(cv, cx, reg);
        }
        // 滚动条每帧现画（不进冻结图：它有自己的显示 / 展开过渡）
        self.vbar.paint(cv, cx);
        self.hbar.paint(cv, cx);
        self.nav.paint_pane(cv, cx);
        if let Some(d) = self.dialog.as_mut() { d.layout(cx, win); d.paint(cv, cx, win); }
        if self.dialog.as_ref().map(|d| d.done(cx.now, cx.anim)).unwrap_or(false) {
            self.dialog = None;
            let p = self.prev_focus.take();
            if p.is_some() { self.set_focus(p, false, cx.now); }
        }
    }
    /// 加载圈局部重绘（平台层）：当前页上活动的加载圈矩形
    pub fn ring_rects(&self) -> Vec<Rect> {
        (0..self.items.len()).filter(|&i| !self.hidden(i) && matches!(&self.items[i].w, W::Ring(r) if r.active)).map(|i| self.items[i].w.rect()).collect()
    }
    /// 加载圈可以单独合成（不被对话框/浮层窗格遮挡）
    pub fn rings_on_top_safe(&self, cx: &Ctx) -> bool { self.dialog.is_none() && !self.nav.pane_vis(cx).overlay }
    /// 只有加载圈在动（其余控件、导航栏、对话框都静止）→ 可以只重绘加载圈所在的小块区域
    pub fn only_rings_animating(&self, cx: &Ctx) -> bool {
        let now = cx.now;
        if !self.rings_on_top_safe(cx) || self.nav.animating(now) { return false; }
        let mut any = false;
        for i in 0..self.items.len() {
            if self.hidden(i) { continue; }
            match &self.items[i].w { W::Ring(r) => any |= r.animating(now), w => if w.animating(now) { return false; } }
        }
        any
    }
    pub fn paint_rings(&mut self, cv: &mut Canvas, cx: &Ctx) {
        for i in 0..self.items.len() { if !self.hidden(i) { if let W::Ring(r) = &mut self.items[i].w { r.paint(cv, cx); } } }
    }
    /// 切换演示页（NavigationView 选中项变化）
    pub fn set_page(&mut self, p: usize, cx: &Ctx) {
        if p >= self.pages.len() || p == self.page { return; }
        for i in 0..self.items.len() { if self.items[i].page == self.page { self.items[i].w.input(&Input::Leave, cx, &self.host); } }
        if self.focus.map(|f| self.items[f].page == self.page).unwrap_or(false) { self.set_focus(None, false, cx.now); }
        self.capture = None;
        self.page = p;
    }
    /// 演示/headless：直接选中某页（含 NavigationView 选中项，无动画）
    pub fn show_page(&mut self, p: usize, cx: &Ctx) { self.nav.select(p, cx.now, false); self.set_page(p, cx); }
    pub fn page_of(&self, id: &str) -> Option<usize> { self.items.iter().find(|i| i.id == id).map(|i| i.page) }
    /// 打开演示用 ContentDialog：文案取自 WinUI-Gallery@6da9e3ab Samples/ContentDialog/ContentDialogPage.xaml.cs:33-37 与 ContentDialogContent.xaml:7
    /// （其中的 CheckBox 未放入：对话框内容目前只支持纯文字，见剩余差异）。
    pub fn open_dialog(&mut self, cx: &Ctx) {
        for i in 0..self.items.len() { self.items[i].w.input(&Input::Leave, cx, &self.host); }
        self.nav.input(&Input::Leave, cx);
        self.capture = None;
        self.nav_capture = false;
        self.nav.focus = None;
        self.prev_focus = self.focus;
        self.set_focus(None, false, cx.now);
        self.dialog = Some(Dialog::new(cx, "Save your work?", "Lorem ipsum dolor sit amet, adipisicing elit.", "Save", "Don't Save", "Cancel", 1));
    }
    /// 只看当前页上可见的控件：其它页的加载圈等不再让主循环空转（v9 空闲占用的主因）
    pub fn animating(&self, now: f64) -> bool { now < self.bars_until || self.nav.animating(now) || (0..self.items.len()).any(|i| !self.hidden(i) && self.items[i].w.animating(now)) || self.dialog.as_ref().map(|d| d.animating(now)).unwrap_or(false) }
    fn set_focus(&mut self, n: Option<usize>, kbd: bool, now: f64) {
        if let Some(o) = self.focus { if Some(o) != n { self.items[o].w.set_focus(false, false, now); } }
        if let Some(i) = n { self.items[i].w.set_focus(true, kbd, now); }
        self.focus = n;
    }
    fn stops(&self) -> Vec<Stop> {
        let mut v: Vec<Stop> = self.nav.tab_stops().iter().map(|f| Stop::Nav(*f)).collect();
        for i in 0..self.items.len() { if self.items[i].w.focusable() && !self.hidden(i) { v.push(Stop::Item(i)); } }
        v
    }
    fn move_focus(&mut self, fwd: bool, now: f64) {
        let st = self.stops();
        let cur = match (self.nav.focus, self.focus) {
            (Some(NavFocus::Toggle), _) => st.iter().position(|s| *s == Stop::Nav(NavFocus::Toggle)),
            (Some(NavFocus::Item(_)), _) => st.iter().position(|s| matches!(s, Stop::Nav(NavFocus::Item(_)))),
            (None, Some(i)) => st.iter().position(|s| *s == Stop::Item(i)),
            _ => None,
        };
        let n = st.len();
        if n == 0 { return; }
        let next = match cur { Some(c) => if fwd { (c + 1) % n } else { (c + n - 1) % n }, None => if fwd { 0 } else { n - 1 } };
        match st[next] {
            Stop::Nav(f) => { self.set_focus(None, false, now); self.nav.focus = Some(f); self.nav.kbd = true; }
            Stop::Item(i) => { self.nav.focus = None; self.set_focus(Some(i), true, now); }
        }
    }
    fn activate(&mut self, i: usize) -> Action {
        match self.items[i].id {
            "theme" => {
                // 循环：跟随系统 → 浅色 → 深色 → 跟随系统
                if self.follow_system { self.follow_system = false; self.theme = Theme::Light; }
                else if self.theme == Theme::Light { self.theme = Theme::Dark; }
                else { self.follow_system = true; self.theme = self.system_theme; }
                self.relabel_theme();
                Action::ToggleTheme
            }
            "accent" => {
                self.pal = (self.pal + 1) % self.palettes.len();
                let t = format!("Accent: {}", self.palettes[self.pal].name);
                if let W::Button(b) = &mut self.items[i].w { b.text = t; }
                Action::None
            }
            "card_dialog" | "show_dialog" => { self.dlg_req = true; Action::None }
            "ring_active" => {
                let on = matches!(&self.items[i].w, W::Check(c) if c.checked == Some(true));
                for it in self.items.iter_mut() { if matches!(it.id, "ring1" | "ring16" | "ring48") { if let W::Ring(r) = &mut it.w { r.active = on; } } }
                Action::None
            }
            "ring_minus" | "ring_plus" => {
                let d = if self.items[i].id == "ring_plus" { 10.0 } else { -10.0 };
                let mut v = 0.0;
                for it in self.items.iter_mut() { if it.id == "ring_det" { if let W::Ring(r) = &mut it.w { r.set_value(r.value + d, self.ring_now, true); v = r.value; } } }
                for it in self.items.iter_mut() { if it.id == "ring_value" { if let W::Label(l) = &mut it.w { l.text = format!("Value: {v}"); } } }
                Action::None
            }
            "mica" => { if let W::Check(c) = &self.items[i].w { self.mica_on = c.checked == Some(true); } Action::ToggleMica }
            // —— InfoBar 演示选项（对应 Gallery 的 Is Open / Message Length / Action Button / Is Icon Visible / Is Closable）
            "ib_open" => {
                let on = matches!(&self.items[i].w, W::Check(c) if c.checked == Some(true));
                let pg = self.items[i].page;
                for it in self.items.iter_mut() { if it.page == pg { if let W::Info(b) = &mut it.w { b.open = on; } } }
                Action::None
            }
            "ib_msg" => {
                let mut long = false;
                for it in self.items.iter_mut() { if it.id == "ib_long" { if let W::Info(b) = &mut it.w { long = b.message != IB_LONG; b.message = if long { IB_LONG } else { IB_SHORT }.into(); } } }
                if let W::Button(b) = &mut self.items[i].w { b.text = format!("Message Length: {}", if long { "Long" } else { "Short" }); }
                Action::None
            }
            "ib_act" => {
                let btn = self.items.iter().position(|it| it.id == "ib_action_button");
                let mut on = false;
                for it in self.items.iter_mut() { if it.id == "ib_long" { if let W::Info(b) = &mut it.w { b.action = if b.action.is_some() { None } else { btn }; on = b.action.is_some(); } } }
                if let W::Button(b) = &mut self.items[i].w { b.text = format!("Action Button: {}", if on { "Button" } else { "None" }); }
                Action::None
            }
            "ib_icon" | "ib_closable" => {
                let on = matches!(&self.items[i].w, W::Check(c) if c.checked == Some(true));
                let icon = self.items[i].id == "ib_icon";
                for it in self.items.iter_mut() { if it.id == "ib_options" { if let W::Info(b) = &mut it.w { if icon { b.icon_visible = on; } else { b.closable = on; } } } }
                Action::None
            }
            // 点了某个 InfoBar 的关闭按钮：焦点移出，Is Open 复选框反映"全部打开"
            _ if matches!(self.items[i].w, W::Info(_)) => {
                if self.focus == Some(i) { self.set_focus(None, false, self.ring_now); }
                let pg = self.items[i].page;
                let all = self.items.iter().filter(|it| it.page == pg).all(|it| !matches!(&it.w, W::Info(b) if !b.open));
                for it in self.items.iter_mut() { if it.id == "ib_open" { if let W::Check(c) = &mut it.w { c.checked = Some(all); } } }
                Action::None
            }
            "disable" => {
                let dis = matches!(&self.items[i].w, W::Check(c) if c.checked == Some(true));
                for it in self.items.iter_mut() { if it.sample { let e = !dis && it.base_enabled; it.w.set_enabled(e); } }
                Action::None
            }
            _ => Action::None,
        }
    }
    pub fn input(&mut self, ev: Input, cx: &Ctx) -> Action {
        if self.dialog.is_some() {
            // 模态：对话框显示期间输入只交给对话框（LayoutRoot 覆盖整个窗口）
            let r = self.dialog.as_mut().and_then(|d| d.input(&ev));
            if let Some(id) = r {
                if let Some(d) = self.dialog.as_mut() { d.hide(cx); }
                let t = match id { 1 => "Result: Primary (Save)", 2 => "Result: Secondary (Don't Save)", _ => "Result: None (Cancel / Esc)" };
                for it in self.items.iter_mut() { if it.id == "dlg_result" { if let W::Label(l) = &mut it.w { l.text = t.into(); } } }
            }
            return Action::None;
        }
        let act = self.input_inner(ev, cx);
        if std::mem::take(&mut self.dlg_req) { self.open_dialog(cx); }
        act
    }
    fn input_inner(&mut self, ev: Input, cx: &Ctx) -> Action {
        // 滚动条（叠在页面视口上方，优先于页面控件）与滚轮
        let vp = self.viewport;
        match &ev {
            Input::Wheel(x, y, d, horiz) => {
                if vp.contains(*x, *y) {
                    let step = *d * crate::scroll::WHEEL_LINES * crate::scroll::LINE;
                    let horiz = *horiz || (!self.vbar.visible && self.hbar.visible);
                    if horiz { self.scroll.0 -= step; self.hbar.active_at = cx.now; } else { self.scroll.1 -= step; self.vbar.active_at = cx.now; }
                }
                return Action::None;
            }
            Input::Move(x, y) => {
                if vp.contains(*x, *y) { self.vbar.active_at = cx.now; self.hbar.active_at = cx.now; }
                if let Some(o) = self.vbar.input(&ev, cx) { self.scroll.1 = o; }
                if let Some(o) = self.hbar.input(&ev, cx) { self.scroll.0 = o; }
                if self.vbar.capturing() || self.hbar.capturing() { return Action::None; }
            }
            Input::Down(x, y, _) => {
                if self.dialog.is_none() && (self.vbar.hit(cx, *x, *y) || self.hbar.hit(cx, *x, *y)) {
                    if let Some(o) = self.vbar.input(&ev, cx) { self.scroll.1 = o; }
                    if let Some(o) = self.hbar.input(&ev, cx) { self.scroll.0 = o; }
                    return Action::None;
                }
            }
            Input::Up(..) => {
                if self.vbar.capturing() || self.hbar.capturing() { self.vbar.input(&ev, cx); self.hbar.input(&ev, cx); return Action::None; }
            }
            Input::Leave => { self.vbar.input(&ev, cx); self.hbar.input(&ev, cx); }
            _ => {}
        }
        let mut act = Action::None;
        self.ring_now = cx.now;
        match &ev {
            Input::Wheel(..) => {}
            Input::Move(x, y) => {
                self.nav.input(&ev, cx);
                let over_nav = self.nav.hit(cx, *x, *y) && !self.capture.is_some();
                for i in 0..self.items.len() {
                    if self.hidden(i) || !(self.capture.is_none() || self.capture == Some(i)) { continue; }
                    if over_nav { self.items[i].w.input(&Input::Leave, cx, &self.host); } else { self.items[i].w.input(&ev, cx, &self.host); }
                }
            }
            Input::Down(x, y, _) => {
                if self.nav.hit(cx, *x, *y) {
                    self.nav_capture = true;
                    self.nav.focus = None;
                    self.set_focus(None, false, cx.now);
                    self.nav.input(&ev, cx);
                    return act;
                }
                self.nav.focus = None;
                let hit = (0..self.items.len()).rev().find(|&i| !self.hidden(i) && self.items[i].w.interactive() && self.items[i].w.hit(*x, *y));
                if let Some(i) = hit {
                    self.capture = Some(i);
                    if self.items[i].w.focusable() { self.set_focus(Some(i), false, cx.now); }
                    self.items[i].w.input(&ev, cx, &self.host);
                }
            }
            Input::Up(x, y) => {
                if std::mem::take(&mut self.nav_capture) {
                    if let Some(p) = self.nav.input(&ev, cx) { self.set_page(p, cx); }
                } else if let Some(i) = self.capture.take() {
                    if self.items[i].w.input(&ev, cx, &self.host) { act = self.activate(i); }
                }
                let mv = Input::Move(*x, *y);
                self.nav.input(&mv, cx);
                let over_nav = self.nav.hit(cx, *x, *y);
                for i in 0..self.items.len() { if !self.hidden(i) { let e = if over_nav { Input::Leave } else { mv.clone() }; self.items[i].w.input(&e, cx, &self.host); } }
            }
            Input::Key { vk: 0x09, down: true, shift, .. } => { self.move_focus(!*shift, cx.now); }
            Input::Key { vk, down, .. } if self.nav.focus.is_some() => {
                if let Some(p) = self.nav.key(*vk, *down, cx.now, cx.anim) { self.set_page(p, cx); }
            }
            Input::Key { .. } | Input::Char(_) | Input::Ime(_) | Input::ImeComp(..) => {
                if let Some(i) = self.focus { if self.items[i].w.input(&ev, cx, &self.host) { act = self.activate(i); } }
            }
            Input::Leave | Input::Blur => { self.nav.input(&ev, cx); for i in 0..self.items.len() { self.items[i].w.input(&ev, cx, &self.host); } }
        }
        act
    }
    /// 右键：返回被点中的可用 TextBox 下标。
    pub fn textbox_at(&self, x: f32, y: f32) -> Option<usize> {
        if self.dialog.is_some() { return None; }
        (0..self.items.len()).find(|&i| !self.hidden(i) && matches!(&self.items[i].w, W::Text(t) if t.enabled && t.rect.contains(x, y)))
    }
    /// 打开右键菜单：聚焦 TextBox、按点击位置调整插入点，返回 GetTextBoxButtonsToAdd 规则下的命令序列。
    pub fn open_context(&mut self, i: usize, cx: &Ctx, x: Option<f32>, can_paste: bool) -> Vec<crate::menu::Cmd> {
        use crate::menu::Cmd;
        self.set_focus(Some(i), false, cx.now);
        let W::Text(t) = &mut self.items[i].w else { return Vec::new() };
        if let Some(x) = x { t.context_click(cx, x); }
        let sel = t.sel_len() > 0;
        let mut v = Vec::new();
        if sel { v.push(Cmd::Cut); }
        if sel { v.push(Cmd::Copy); }
        if can_paste { v.push(Cmd::Paste); }
        if t.can_undo() { v.push(Cmd::Undo); }
        if t.can_redo() { v.push(Cmd::Redo); }
        if !t.text.is_empty() { v.push(Cmd::SelectAll); }
        v
    }
    pub fn exec_cmd(&mut self, i: usize, cmd: crate::menu::Cmd) {
        let host = &self.host;
        if let W::Text(t) = &mut self.items[i].w { t.exec(cmd, host); }
    }
    pub fn focused_text(&self) -> Option<&TextBox> { match self.focus.map(|i| &self.items[i].w) { Some(W::Text(t)) => Some(t), _ => None } }
    pub fn caret_rect(&self, cx: &Ctx) -> Option<Rect> { self.focused_text().map(|t| t.caret_rect(cx)) }
    pub fn wants_blink(&self) -> bool { self.focused_text().is_some() }
    pub fn ibeam_at(&self, cx: &Ctx, x: f32, y: f32) -> bool { (0..self.items.len()).any(|i| !self.hidden(i) && matches!(&self.items[i].w, W::Text(t) if t.ibeam(cx, x, y))) }
    /// headless 用：把若干示例控件置于指定交互状态（用于状态矩阵截图）。
    pub fn demo_states(&mut self, cx: &Ctx) {
        for i in 0..self.items.len() {
            let id = self.items[i].id;
            match (&mut self.items[i].w, id) {
                (W::Button(b), "b1") => { b.over = true; }
                (W::Button(b), "b2") => { b.over = true; b.pressed = true; }
                (W::Button(b), "accent") => { b.focused = true; b.kbd = true; }
                (W::Check(c), "c1") => { c.checked = Some(true); c.over = true; c.focused = true; c.kbd = true; }
                (W::Check(c), "c2") => { c.checked = None; c.pressed = true; c.over = true; }
                (W::Text(t), "t1") => { t.text = "Fluent".into(); t.caret = 6; t.anchor = 0; t.set_focus(true, true, cx.now); }
                (W::Text(t), "t2") => { t.over = true; }
                _ => {}
            }
        }
        self.focus = None;
    }
}
