//! fluent-headless：与 demo 完全相同的渲染路径（CPU 光栅）离屏出图，用于自动对比与回归。
//! 用法：fluent-headless <输出目录>；环境变量 FLUENT_FONT_DIR 指向字体目录（Windows 上通常为 C:\Windows\Fonts）。
use fluent::canvas::Canvas;
use fluent::gen::anim_accept::ACCEPT;
use fluent::geom::Rect;
use fluent::res::*;
use fluent::scene::Scene;
use fluent::text::Fonts;
use fluent::ui::*;

fn save(cv: &Canvas, path: &std::path::Path) {
    let rgba = fluent::png::from_premul(cv.pm.data());
    std::fs::write(path, fluent::png::encode(cv.pm.width(), cv.pm.height(), &rgba)).expect("write png");
}
/// 逐控件 × 状态 × 主题 × DPI 出图（命名与 tools/refcap 完全一致，供 tools/compare.py 自动对比）。
fn controls_matrix(out: &std::path::Path, fonts: &Fonts) {
    use fluent::controls::{Button, CheckBox, TextBox};
    const PAD: f32 = 8.0; // 留出焦点框外扩空间（演示/对比约定，非控件样式）
    for theme in [Theme::Light, Theme::Dark] {
        for scale in [1.0f32, 1.25, 1.5, 2.0] {
            let res = Res { theme, palette: PALETTE_WIN11_DEFAULT };
            let cx = Ctx { res: &res, fonts, scale, now: 100.0, anim: false, blink_ms: 0 };
            let tn = if theme == Theme::Light { "light" } else { "dark" };
            let sn = (scale * 100.0).round() as u32;
            let mut shots: Vec<(String, Box<dyn FnMut(&mut Canvas, &Ctx) -> ()>, (f32, f32))> = Vec::new();
            for (bn, st) in ["button", "accentbutton"].iter().flat_map(|b| ["normal", "pointerover", "pressed", "disabled", "focused"].map(move |s| (*b, s))) {
                let accent = bn == "accentbutton";
                let mut b = if accent { Button::accent("Button") } else { Button::new("Button") };
                match st { "pointerover" => b.over = true, "pressed" => { b.over = true; b.pressed = true; } "disabled" => b.enabled = false, "focused" => { b.focused = true; b.kbd = true; } _ => {} }
                let (w, h) = b.measure(&cx);
                b.rect = Rect::new(PAD, PAD, w, h);
                shots.push((format!("{bn}_{st}"), Box::new(move |cv, cx| b.paint(cv, cx)), (w, h)));
            }
            for (cn, chk) in [("unchecked", Some(false)), ("checked", Some(true)), ("indeterminate", None)] {
                for st in ["normal", "pointerover", "pressed", "disabled", "focused"] {
                    let mut c = CheckBox::new("CheckBox", true);
                    c.checked = chk;
                    match st { "pointerover" => c.over = true, "pressed" => { c.over = true; c.pressed = true; } "disabled" => c.enabled = false, "focused" => { c.focused = true; c.kbd = true; } _ => {} }
                    let (w, h) = c.measure(&cx);
                    c.rect = Rect::new(PAD, PAD, w, h);
                    shots.push((format!("checkbox_{cn}_{st}"), Box::new(move |cv, cx| c.paint(cv, cx)), (w, h)));
                }
            }
            for (tn2, txt) in [("empty", ""), ("text", "Text")] {
                for st in ["normal", "pointerover", "focused", "disabled"] {
                    let mut t = TextBox::new("Placeholder", None, txt, 200.0);
                    match st { "pointerover" => t.over = true, "focused" => t.set_focus(true, true, 100.0), "disabled" => t.enabled = false, _ => {} }
                    let (w, h) = t.measure(&cx);
                    t.rect = Rect::new(PAD, PAD, w, h);
                    shots.push((format!("textbox_{tn2}_{st}"), Box::new(move |cv, cx| t.paint(cv, cx)), (w, h)));
                }
            }
            for (name, mut paint, (w, h)) in shots {
                let mut cv = Canvas::new(((w + 2.0 * PAD) * scale).ceil() as u32, ((h + 2.0 * PAD) * scale).ceil() as u32, scale);
                cv.clear(res.brush("ApplicationPageBackgroundThemeBrush").and_then(|x| x.solid()).unwrap_or(0));
                paint(&mut cv, &cx);
                save(&cv, &out.join(format!("{name}_{tn}_{sn}.png")));
            }
        }
    }
}
/// 渲染一帧：窗口尺寸 (w, h) DIP
fn frame(sc: &mut Scene, cx: &Ctx, w: f32, h: f32) -> Canvas {
    let mut cv = Canvas::new((w * cx.scale).ceil() as u32, (h * cx.scale).ceil() as u32, cx.scale);
    sc.paint(&mut cv, cx, false);
    cv
}
fn crop(cv: &Canvas, r: Rect, pad: f32) -> Canvas {
    let s = cv.scale;
    let x0 = ((r.x - pad) * s).floor().max(0.0) as u32;
    let y0 = ((r.y - pad) * s).floor().max(0.0) as u32;
    let x1 = (((r.right() + pad) * s).ceil() as u32).min(cv.pm.width());
    let y1 = (((r.bottom() + pad) * s).ceil() as u32).min(cv.pm.height());
    let rect = tiny_skia::IntRect::from_xywh(x0 as i32, y0 as i32, x1 - x0, y1 - y0).unwrap();
    Canvas { pm: cv.pm.clone_rect(rect).unwrap(), scale: s, off: (0.0, 0.0), region: None }
}
/// NavigationView 外壳：各演示页、Auto 三种显示模式、窗格开合与选中指示条动画逐帧、条目与按钮状态矩阵
fn nav_shell(out: &std::path::Path, fonts: &Fonts) {
    use fluent::nav::Mode;
    let info = vec![format!("Headless · CPU tiny-skia · {}", fonts.summary)];
    for theme in [Theme::Light, Theme::Dark] {
        let tn = if theme == Theme::Light { "light" } else { "dark" };
        let res = Res { theme, palette: PALETTE_WIN11_DEFAULT };
        let mk = |scale: f32, now: f64, anim: bool| Ctx { res: &res, fonts, scale, now, anim, blink_ms: 0 };
        // 各页（Expanded，150%）
        let mut sc = Scene::new(&info, false, false, vec![PALETTE_WIN11_DEFAULT], theme);
        sc.layout(&mk(1.5, 1.0, false));
        let (w, h) = sc.size;
        for p in 0..sc.pages.len() {
            sc.show_page(p, &mk(1.5, 1.0, false));
            let cv = frame(&mut sc, &mk(1.5, 1.0, false), w, h);
            save(&cv, &out.join(format!("page{}_{}_{tn}_150.png", p, sc.pages[p].title.to_lowercase())));
        }
        // Auto 显示模式：Expanded（≥1008）/ Compact（641..1008）/ Minimal（<641），窗格关闭与打开
        for (tag, ww, open) in [("expanded", w, true), ("compact_closed", 900.0, false), ("compact_open", 900.0, true), ("minimal_closed", 600.0, false), ("minimal_open", 600.0, true)] {
            let mut sc = Scene::new(&info, false, false, vec![PALETTE_WIN11_DEFAULT], theme);
            sc.layout(&mk(1.5, 1.0, false));
            let _ = frame(&mut sc, &mk(1.5, 1.0, false), ww, h);
            if open && !sc.nav.open { sc.nav.toggle_pane(1.0, false); }
            let cv = frame(&mut sc, &mk(1.5, 2.0, false), ww, h);
            let m = match sc.nav.mode { Mode::Expanded => "E", Mode::Compact => "C", Mode::Minimal => "M" };
            save(&cv, &out.join(format!("nav_{tag}_{tn}_150.png")));
            println!("nav_{tag}_{tn}: mode={m} open={} size={}x{}", sc.nav.open, cv.pm.width(), cv.pm.height());
        }
        if theme == Theme::Dark { continue; }
        // 窗格动画逐帧（浅色 150%）
        for (tag, ww, times) in [("expanded_close", w, &[0.0f64, 0.05, 0.1, 0.15, 0.2][..]), ("expanded_open", w, &[0.0, 0.05, 0.1, 0.15, 0.2][..]),
                                 ("compact_open", 900.0, &[0.0, 0.05, 0.12, 0.2, 0.35][..]), ("minimal_open", 600.0, &[0.0, 0.05, 0.12, 0.2, 0.35][..])] {
            for (k, t) in times.iter().enumerate() {
                let mut sc = Scene::new(&info, false, false, vec![PALETTE_WIN11_DEFAULT], theme);
                sc.layout(&mk(1.5, 1.0, true));
                if tag == "expanded_open" { sc.nav.toggle_pane(0.5, false); }
                let _ = frame(&mut sc, &mk(1.5, 1.0, true), ww, h);
                sc.nav.toggle_pane(10.0, true);
                let cv = frame(&mut sc, &mk(1.5, 10.0 + t, true), ww, h);
                save(&cv, &out.join(format!("nav_anim_{tag}_f{k}_{:03}ms.png", (t * 1000.0).round() as u32)));
            }
        }
        // ProgressRing：不确定模式 2 秒循环取 9 帧、确定模式 Value 70，放大 4 倍（浅色/深色）
    for theme in [Theme::Light, Theme::Dark] {
        let tn = if theme == Theme::Light { "light" } else { "dark" };
        let res = Res { theme, palette: PALETTE_WIN11_DEFAULT };
        let scale = 4.0f32;
        let n = 9;
        let mut cv = Canvas::new((n as f32 * 40.0 * scale) as u32, (40.0 * scale) as u32, scale);
        cv.clear(res.brush("ApplicationPageBackgroundThemeBrush").and_then(|x| x.solid()).unwrap_or(0));
        for k in 0..n {
            let cx = Ctx { res: &res, fonts, scale, now: 2.0 * k as f64 / (n - 1) as f64 * 0.999, anim: true, blink_ms: 0 };
            let mut r = fluent::progress::ProgressRing::new(true);
            r.rect = Rect::new(4.0 + k as f32 * 40.0, 4.0, 32.0, 32.0);
            r.paint(&mut cv, &cx);
        }
        save(&cv, &out.join(format!("progressring_indeterminate_{tn}_x4.png")));
    }
    // 选中指示条：Button → Expander（同层级，600ms），放大 2 倍裁剪窗格
        for (k, t) in [0.0f64, 0.1, 0.199, 0.201, 0.3, 0.4, 0.6].iter().enumerate() {
            let mut sc = Scene::new(&info, false, false, vec![PALETTE_WIN11_DEFAULT], theme);
            sc.layout(&mk(2.0, 1.0, true));
            let _ = frame(&mut sc, &mk(2.0, 1.0, true), w, h);
            sc.nav.select(4, 10.0, true);
            let cv = frame(&mut sc, &mk(2.0, 10.0 + t, true), w, h);
            let r = sc.nav.item_rect(0);
            let r4 = sc.nav.item_rect(4);
            save(&crop(&cv, Rect::new(0.0, r.y, 120.0, r4.bottom() - r.y), 8.0), &out.join(format!("nav_indicator_f{k}_{:03}ms_x2.png", (t * 1000.0).round() as u32)));
        }
    }
}
/// NavigationView 状态矩阵（与 --controls 同目录）：条目 8 态 + 汉堡/返回按钮，浅/深 × 4 DPI
fn nav_matrix(ctl: &std::path::Path, fonts: &Fonts) {
    let info = vec![format!("Headless · CPU tiny-skia · {}", fonts.summary)];
    // 状态矩阵：条目 8 态 + 汉堡/返回按钮，浅/深 × 4 DPI（裁剪出单个部件，四周留 8）
    for theme in [Theme::Light, Theme::Dark] {
        let tn = if theme == Theme::Light { "light" } else { "dark" };
        let res = Res { theme, palette: PALETTE_WIN11_DEFAULT };
        for scale in [1.0f32, 1.25, 1.5, 2.0] {
            let sn = (scale * 100.0).round() as u32;
            let cx = Ctx { res: &res, fonts, scale, now: 1.0, anim: false, blink_ms: 0 };
            for st in ["normal", "pointerover", "pressed", "selected", "pointeroverselected", "pressedselected", "disabled", "focused"] {
                let mut sc = Scene::new(&info, false, false, vec![PALETTE_WIN11_DEFAULT], theme);
                sc.layout(&cx);
                let (w, h) = sc.size;
                let i = if st.contains("selected") { 0 } else { 2 };
                {
                    let it = &mut sc.nav.items[i];
                    match st { "pointerover" | "pointeroverselected" => it.over = true, "pressed" | "pressedselected" => { it.over = true; it.pressed = true; } "disabled" => it.enabled = false, _ => {} }
                }
                if st == "focused" { sc.nav.focus = Some(fluent::nav::NavFocus::Item(i)); sc.nav.kbd = true; }
                let cv = frame(&mut sc, &cx, w, h);
                save(&crop(&cv, sc.nav.item_rect(i), 8.0), &ctl.join(format!("navitem_{st}_{tn}_{sn}.png")));
            }
            for (name, ind, sz) in [("indeterminate16", true, 16.0f32), ("indeterminate32", true, 32.0), ("indeterminate48", true, 48.0), ("determinate70", false, 32.0), ("inactive", true, 32.0)] {
                let mut r = fluent::progress::ProgressRing::new(ind);
                r.size = Some(sz);
                if !ind { r.set_value(70.0, 0.0, false); }
                if name == "inactive" { r.active = false; }
                let cx2 = Ctx { res: &res, fonts, scale, now: 0.3, anim: true, blink_ms: 0 };
                r.rect = Rect::new(8.0, 8.0, sz, sz);
                let mut cv = Canvas::new(((sz + 16.0) * scale).ceil() as u32, ((sz + 16.0) * scale).ceil() as u32, scale);
                cv.clear(res.brush("ApplicationPageBackgroundThemeBrush").and_then(|x| x.solid()).unwrap_or(0));
                r.paint(&mut cv, &cx2);
                save(&cv, &ctl.join(format!("progressring_{name}_{tn}_{sn}.png")));
            }
            for (name, over, pressed) in [("normal", false, false), ("pointerover", true, false), ("pressed", true, true)] {
                let mut sc = Scene::new(&info, false, false, vec![PALETTE_WIN11_DEFAULT], theme);
                sc.layout(&cx);
                let (w, h) = sc.size;
                sc.nav.demo_toggle(over, pressed);
                let cv = frame(&mut sc, &cx, w, h);
                save(&crop(&cv, sc.nav.toggle_rect(), 8.0), &ctl.join(format!("navtoggle_{name}_{tn}_{sn}.png")));
            }
            {
                let mut sc = Scene::new(&info, false, false, vec![PALETTE_WIN11_DEFAULT], theme);
                sc.layout(&cx);
                let (w, h) = sc.size;
                sc.nav.focus = Some(fluent::nav::NavFocus::Toggle); sc.nav.kbd = true;
                let cv = frame(&mut sc, &cx, w, h);
                save(&crop(&cv, sc.nav.toggle_rect(), 8.0), &ctl.join(format!("navtoggle_focused_{tn}_{sn}.png")));
            }
            for (name, enabled, over, pressed) in [("disabled", false, false, false), ("normal", true, false, false), ("pointerover", true, true, false), ("pressed", true, true, true)] {
                let mut sc = Scene::new(&info, false, false, vec![PALETTE_WIN11_DEFAULT], theme);
                sc.layout(&cx);
                let (w, h) = sc.size;
                sc.nav.back_enabled = enabled;
                sc.nav.demo_back(over, pressed);
                let cv = frame(&mut sc, &cx, w, h);
                save(&crop(&cv, sc.nav.back_rect(), 8.0), &ctl.join(format!("navback_{name}_{tn}_{sn}.png")));
            }
        }
    }
}

/// 性能：外壳整帧渲染耗时（CPU 光栅，含布局），窗格开合 + 指示条动画 + 悬停变化循环；输出平均 / P95 / 最大毫秒
fn bench(fonts: &Fonts) {
    let info = vec![String::new()];
    for theme in [Theme::Light, Theme::Dark] {
        let res = Res { theme, palette: PALETTE_WIN11_DEFAULT };
        for scale in [1.0f32, 1.5, 2.0] {
            let mut sc = Scene::new(&info, false, false, vec![PALETTE_WIN11_DEFAULT], theme);
            let cx0 = Ctx { res: &res, fonts, scale, now: 0.0, anim: true, blink_ms: 0 };
            sc.layout(&cx0);
            let (w, h) = sc.size;
            let mut cv = Canvas::new((w * scale).ceil() as u32, (h * scale).ceil() as u32, scale);
            let mut times = Vec::new();
            let n = 240;
            for f in 0..n {
                let now = 1.0 + f as f64 / 60.0;
                let cx = Ctx { res: &res, fonts, scale, now, anim: true, blink_ms: 0 };
                if f % 40 == 0 { sc.nav.toggle_pane(now, true); }
                if f % 40 == 20 { let next = (sc.nav.selected + 1) % sc.nav.count(); let _ = sc.nav.select(next, now, true); sc.set_page(next, &cx); }
                let r = sc.nav.item_rect(f % 6);
                sc.input(fluent::ui::Input::Move(r.x + 10.0, r.y + 10.0), &cx);
                let t0 = std::time::Instant::now();
                sc.paint(&mut cv, &cx, false);
                times.push(t0.elapsed().as_secs_f64() * 1000.0);
            }
            times.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let avg = times.iter().sum::<f64>() / n as f64;
            println!("bench {} {:>3}% {}x{}px: avg {:.2} ms  p95 {:.2} ms  max {:.2} ms  ({} frames)", if theme == Theme::Light { "light" } else { "dark " },
                (scale * 100.0) as u32, cv.pm.width(), cv.pm.height(), avg, times[n * 95 / 100], times[n - 1], n);
        }
    }
}

/// InfoBar 状态矩阵：四种严重性、长消息 + ActionButton（竖排）、关闭按钮悬停/按下、无图标无关闭按钮；浅/深 × 4 DPI。
/// 文案：WinUI-Gallery@6da9e3ab Samples/InfoBar/InfoBarPage.xaml:27 与 InfoBarPage.xaml.cs:49。
fn infobar_matrix(out: &std::path::Path, fonts: &Fonts) {
    use fluent::controls::Button;
    use fluent::infobar::{InfoBar, Severity};
    const PAD: f32 = 8.0;
    const W: f32 = 520.0;
    let msg = "Essential app message for your users to be informed of, acknowledge, or take action on.";
    let long = "A long essential app message for your users to be informed of, acknowledge, or take action on. Lorem ipsum dolor sit amet, consectetur adipiscing elit. Proin dapibus dolor vitae justo rutrum, ut lobortis nibh mattis. Aenean id elit commodo, semper felis nec.";
    for theme in [Theme::Light, Theme::Dark] {
        for scale in [1.0f32, 1.25, 1.5, 2.0] {
            let res = Res { theme, palette: PALETTE_WIN11_DEFAULT };
            let cx = Ctx { res: &res, fonts, scale, now: 100.0, anim: false, blink_ms: 0 };
            let tn = if theme == Theme::Light { "light" } else { "dark" };
            let sn = (scale * 100.0).round() as u32;
            let cases: [(&str, Severity, &str, bool, u8); 8] = [
                ("informational", Severity::Informational, msg, false, 0), ("success", Severity::Success, msg, false, 0),
                ("warning", Severity::Warning, msg, false, 0), ("error", Severity::Error, msg, false, 0),
                ("long_action", Severity::Informational, long, true, 0), ("close_pointerover", Severity::Informational, msg, false, 1),
                ("close_pressed", Severity::Informational, msg, false, 2), ("noicon_noclose", Severity::Warning, msg, false, 3)];
            for (name, sev, text, action, st) in cases {
                let mut ib = InfoBar::new("Title", text, sev, W);
                let mut btn = Button::new("Action");
                if action { ib.action_size = Some(btn.measure(&cx)); }
                match st { 1 => ib.close.over = true, 2 => { ib.close.over = true; ib.close.pressed = true; } 3 => { ib.icon_visible = false; ib.closable = false; } _ => {} }
                let (w, h) = ib.measure(&cx);
                ib.place(Rect::new(PAD, PAD, w, h));
                let mut cv = Canvas::new(((w + 2.0 * PAD) * scale).ceil() as u32, ((h + 2.0 * PAD) * scale).ceil() as u32, scale);
                cv.clear(res.brush("ApplicationPageBackgroundThemeBrush").and_then(|x| x.solid()).unwrap_or(0));
                ib.paint(&mut cv, &cx);
                if let Some(r) = ib.action_rect { btn.rect = r; btn.paint(&mut cv, &cx); }
                save(&cv, &out.join(format!("infobar_{name}_{tn}_{sn}.png")));
            }
        }
    }
}

/// 彩色 emoji 样张（仅当字体目录里有 seguiemj.ttf 时输出）：TextBlock 级文字，浅/深色 150%。
fn emoji_sample(out: &std::path::Path, fonts: &Fonts) {
    if fonts.emoji.is_none() { return; }
    let text = "Emoji \u{1F600}\u{1F389}\u{1F44D}\u{1F3FD}\u{2764}\u{FE0F}\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} \u{2615}\u{1F680}\u{1F308}";
    for theme in [Theme::Light, Theme::Dark] {
        let res = Res { theme, palette: PALETTE_WIN11_DEFAULT };
        let scale = 1.5f32;
        let cx = Ctx { res: &res, fonts, scale, now: 0.0, anim: false, blink_ms: 0 };
        let sizes = [14.0f32, 20.0, 28.0, 40.0];
        let mut cv = Canvas::new((560.0 * scale) as u32, (150.0 * scale) as u32, scale);
        cv.clear(res.brush("ApplicationPageBackgroundThemeBrush").and_then(|x| x.solid()).unwrap_or(0));
        let fg = res.brush("TextFillColorPrimaryBrush").and_then(|x| x.solid()).unwrap_or(0xFF000000);
        let mut y = 8.0;
        for fs in sizes {
            let sh = cx.fonts.shape(text, fs, 400);
            let (asc, _, lh) = cx.fonts.line(fs, 400);
            cx.fonts.draw(&mut cv, &sh, 8.0, y + asc, fg, None);
            y += lh + 2.0;
        }
        save(&cv, &out.join(format!("emoji_sample_{}_150.png", if theme == Theme::Light { "light" } else { "dark" })));
    }
}

/// 导航窗格开/关动画逐帧计时（与 demo 相同的整帧绘制路径）：展开 / 紧凑浮层 / 最小浮层 × 100/150/200%。
fn bench_nav(fonts: &Fonts) {
    use fluent::nav::Mode;
    let info = vec!["bench".to_string()];
    for (tag, ww) in [("expanded", 1205.0f32), ("compact", 900.0), ("minimal", 600.0)] {
        for scale in [1.0f32, 1.5, 2.0] {
            let res = Res { theme: Theme::Light, palette: PALETTE_WIN11_DEFAULT };
            let mk = |now: f64| Ctx { res: &res, fonts, scale, now, anim: true, blink_ms: 0 };
            let mut sc = Scene::new(&info, false, false, vec![PALETTE_WIN11_DEFAULT], Theme::Light);
            sc.layout(&mk(1.0));
            let h = 525.0f32;
            let _ = frame(&mut sc, &mk(1.0), ww, h);
            let mut times = Vec::new();
            for open in [true, false] {
                let t0 = 10.0 + if open { 0.0 } else { 5.0 };
                sc.nav.toggle_pane(t0, true);
                let n = if open { 22 } else { 8 };
                for k in 0..n {
                    let t = t0 + k as f64 * 0.016;
                    let st = std::time::Instant::now();
                    let _ = frame(&mut sc, &mk(t), ww, h);
                    times.push(st.elapsed().as_secs_f64() * 1000.0);
                }
            }
            let avg = times.iter().sum::<f64>() / times.len() as f64;
            let max = times.iter().cloned().fold(0.0, f64::max);
            let m = match sc.nav.mode { Mode::Expanded => "E", Mode::Compact => "C", Mode::Minimal => "M" };
            println!("nav {tag:8} mode={m} {:3}% {}x{}px: avg {avg:.2} ms  max {max:.2} ms ({} frames)", (scale * 100.0) as u32, (ww * scale) as u32, (h * scale) as u32, times.len());
        }
    }
}

/// 局部重绘正确性：各页面 × 多种状态（静止 / 悬停 / Expander 展开中 / 浮层窗格动画中 / 对话框动画中），
/// 随机取区域单独绘制（paint_region），与整帧绘制的对应区域逐像素比较。
fn verify_regions(fonts: &Fonts) {
    let info = vec!["verify".to_string()];
    let (mut total, mut bad) = (0u32, 0u32);
    let mut seed = 0x1234_5678u32;
    let mut rnd = move |n: u32| { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; seed % n.max(1) };
    for theme in [Theme::Light, Theme::Dark] {
        for scale in [1.0f32, 1.5] {
            let res = Res { theme, palette: PALETTE_WIN11_DEFAULT };
            let mk = |now: f64| Ctx { res: &res, fonts, scale, now, anim: true, blink_ms: 530 };
            for (case, ww) in [("expanded", 0.0f32), ("compact", 900.0), ("minimal", 600.0)] {
                let mut sc = Scene::new(&info, false, false, vec![PALETTE_WIN11_DEFAULT], theme);
                sc.layout(&mk(1.0));
                let (w0, h0) = sc.size;
                let w = if ww > 0.0 { ww } else { w0 };
                let (pw, ph) = ((w * scale).ceil() as u32, (h0 * scale).ceil() as u32);
                let win = (pw as f32 / scale, ph as f32 / scale);
                for p in 0..sc.pages.len() {
                    sc.show_page(p, &mk(1.0));
                    let mut states: Vec<(String, f64)> = vec![("static".into(), 5.0)];
                    // 悬停在页面第一个可交互控件上
                    let r = sc.items.iter().find(|it| it.page == p && it.sample).map(|it| it.w_rect());
                    let mut t = 5.0f64;
                    let mut work = Canvas::new(pw, ph, scale);
                    let mut check = |sc: &mut Scene, tag: &str, now: f64, total: &mut u32, bad: &mut u32| {
                        let cx = mk(now);
                        let mut full = Canvas::new(pw, ph, scale);
                        sc.paint(&mut full, &cx, false);
                        for _ in 0..10 {
                            let (x0, y0) = (rnd(pw - 1), rnd(ph - 1));
                            let (rw, rh) = (1 + rnd((pw - x0).min(400)), 1 + rnd((ph - y0).min(300)));
                            // 持久整窗画布（上面残留着其它内容）只更新这一块
                            work.region = Some(Rect::new(x0 as f32 / scale, y0 as f32 / scale, rw as f32 / scale, rh as f32 / scale));
                            sc.paint_region(&mut work, &cx, false, win);
                            work.region = None;
                            let (fd, rd) = (full.pm.data(), work.pm.data());
                            let mut diff = 0u32;
                            for y in 0..rh { for x in 0..rw {
                                let a = (((y0 + y) * pw + x0 + x) * 4) as usize; let b = a;
                                for c in 0..4 { diff = diff.max((fd[a + c] as i32 - rd[b + c] as i32).unsigned_abs()); }
                            } }
                            *total += 1;
                            if diff > 0 { *bad += 1; if *bad <= 12 { println!("  MISMATCH {case} page{p} {tag} t={now:.3} region ({x0},{y0}) {rw}x{rh} maxdiff={diff}"); } }
                        }
                    };
                    check(&mut sc, "static", t, &mut total, &mut bad);
                    if let Some(r) = r {
                        let cx = mk(t);
                        sc.input(Input::Move(r.x + r.w * 0.5, r.y + r.h * 0.5), &cx);
                        t += 0.04; check(&mut sc, "hover-mid", t, &mut total, &mut bad);
                        t += 0.5; check(&mut sc, "hover", t, &mut total, &mut bad);
                        let cx = mk(t);
                        sc.input(Input::Leave, &cx);
                    }
                    if ww > 0.0 && p == 0 {
                        sc.nav.toggle_pane(t, true);
                        check(&mut sc, "pane-open-mid", t + 0.06, &mut total, &mut bad);
                        t += 1.0;
                        sc.nav.toggle_pane(t, true);
                        check(&mut sc, "pane-close-mid", t + 0.04, &mut total, &mut bad);
                        t += 1.0;
                    }
                    if ww == 0.0 && sc.pages[p].title == "Expander" {
                        if let Some(e) = sc.items.iter().find(|it| it.id == "e1").map(|it| it.w_rect()) {
                            let cx = mk(t);
                            sc.input(Input::Down(e.x + 30.0, e.y + 20.0, 1), &cx);
                            sc.input(Input::Up(e.x + 30.0, e.y + 20.0), &cx);
                            check(&mut sc, "expand-mid", t + 0.1, &mut total, &mut bad);
                            check(&mut sc, "expand-end", t + 1.0, &mut total, &mut bad);
                            t += 1.5;
                        }
                    }
                    if ww == 0.0 && sc.pages[p].title == "ContentDialog" {
                        sc.open_dialog(&mk(t));
                        check(&mut sc, "dialog-mid", t + 0.06, &mut total, &mut bad);
                        check(&mut sc, "dialog", t + 1.0, &mut total, &mut bad);
                        states.clear();
                    }
                }
            }
        }
    }
    println!("region verify: {total} regions compared, {bad} mismatched");
}

/// 逐组件性能：每个场景模拟平台层的一次更新（排版 + 指纹差分 + 只画变化区域），统计重绘面积与耗时；
/// 同时给出整帧绘制耗时作对照。空闲（无输入、无动画）应为 0 次绘制。
fn perf(fonts: &Fonts) {
    let info = vec!["perf".to_string()];
    let scale = 1.5f32;
    let res = Res { theme: Theme::Light, palette: PALETTE_WIN11_DEFAULT };
    let mk = |now: f64| Ctx { res: &res, fonts, scale, now, anim: true, blink_ms: 530 };
    let work = std::cell::RefCell::new(Canvas::new((2000.0 * scale) as u32, (1000.0 * scale) as u32, scale));
    let run = |sc: &mut Scene, now: f64, win: (f32, f32)| -> (f64, f32, usize) {
        let cx = mk(now);
        let st = std::time::Instant::now();
        let d = sc.damage(&cx, win);
        let rects = if d.full { vec![Rect::new(0.0, 0.0, win.0, win.1)] } else { d.rects };
        let mut area = 0.0f32;
        for r in &rects {
            let (x0, y0) = ((r.x * scale).floor().max(0.0), (r.y * scale).floor().max(0.0));
            let (x1, y1) = ((r.right() * scale).ceil().min(win.0 * scale), (r.bottom() * scale).ceil().min(win.1 * scale));
            if x1 <= x0 || y1 <= y0 { continue; }
            work.borrow_mut().region = Some(Rect::new(x0 / scale, y0 / scale, (x1 - x0) / scale, (y1 - y0) / scale));
            sc.paint_region(&mut work.borrow_mut(), &cx, false, win);
            work.borrow_mut().region = None;
            area += (x1 - x0) * (y1 - y0);
        }
        (st.elapsed().as_secs_f64() * 1000.0, area / (win.0 * win.1 * scale * scale) * 100.0, rects.len())
    };
    let report = |name: &str, frames: &[(f64, f32, usize)]| {
        let painted: Vec<&(f64, f32, usize)> = frames.iter().filter(|f| f.2 > 0).collect();
        let avg = frames.iter().map(|f| f.0).sum::<f64>() / frames.len().max(1) as f64;
        let max = frames.iter().map(|f| f.0).fold(0.0, f64::max);
        let area = painted.iter().map(|f| f.1).sum::<f32>() / painted.len().max(1) as f32;
        println!("{name:34} frames {:3}  painted {:3}  avg {avg:6.3} ms  max {max:6.3} ms  area {area:5.1}% of window", frames.len(), painted.len());
    };
    let mut sc = Scene::new(&info, false, false, vec![PALETTE_WIN11_DEFAULT], Theme::Light);
    sc.layout(&mk(1.0));
    let win = sc.size;
    // 整帧对照
    let mut full = Canvas::new((win.0 * scale).ceil() as u32, (win.1 * scale).ceil() as u32, scale);
    let st = std::time::Instant::now();
    for k in 0..20 { sc.paint(&mut full, &mk(1.0 + k as f64 * 0.016), false); }
    println!("{:34} {:.3} ms per full frame ({}x{} px)", "reference: full repaint", st.elapsed().as_secs_f64() * 1000.0 / 20.0, full.pm.width(), full.pm.height());
    let mut t = 2.0f64;
    for p in 0..sc.pages.len() {
        let title = sc.pages[p].title;
        sc.show_page(p, &mk(t));
        let _ = run(&mut sc, t, win); t += 0.016;
        // 空闲：连续 30 次更新
        let fr: Vec<_> = (0..30).map(|_| { t += 0.016; run(&mut sc, t, win) }).collect();
        report(&format!("{title}: idle (no input)"), &fr);
        // 悬停每个可交互控件（各 25 帧，覆盖过渡动画）
        let targets: Vec<Rect> = sc.items.iter().filter(|it| it.page == p && it.sample).map(|it| it.w_rect()).collect();
        let mut fr = Vec::new();
        for r in &targets {
            sc.input(Input::Move(r.x + r.w * 0.5, r.y + r.h * 0.5), &mk(t));
            for _ in 0..12 { t += 0.016; fr.push(run(&mut sc, t, win)); }
        }
        sc.input(Input::Leave, &mk(t));
        for _ in 0..12 { t += 0.016; fr.push(run(&mut sc, t, win)); }
        if !fr.is_empty() { report(&format!("{title}: hover each control"), &fr); }
        // 鼠标在空白处移动（外观不变）
        let fr: Vec<_> = (0..30).map(|k| { sc.input(Input::Move(win.0 - 5.0, win.1 - 5.0 - k as f32 * 0.1), &mk(t)); t += 0.008; run(&mut sc, t, win) }).collect();
        report(&format!("{title}: mouse move over empty area"), &fr);
    }
    // 动画：Expander 展开 / 折叠
    if let Some(p) = sc.page_of("e1") {
        sc.show_page(p, &mk(t)); let _ = run(&mut sc, t, win);
        for tag in ["expand", "collapse"] {
            let e = sc.items.iter().find(|it| it.id == "e1").map(|it| it.w_rect()).unwrap();
            sc.input(Input::Down(e.x + 30.0, e.y + 20.0, 1), &mk(t)); sc.input(Input::Up(e.x + 30.0, e.y + 20.0), &mk(t));
            let fr: Vec<_> = (0..45).map(|_| { t += 0.016; run(&mut sc, t, win) }).collect();
            report(&format!("Expander: {tag} animation"), &fr);
        }
        let x = sc.items.iter().find(|it| it.id == "sx").map(|it| it.w_rect()).unwrap();
        for tag in ["expand", "collapse"] {
            sc.input(Input::Down(x.x + 30.0, x.y + 20.0, 1), &mk(t)); sc.input(Input::Up(x.x + 30.0, x.y + 20.0), &mk(t));
            let fr: Vec<_> = (0..45).map(|_| { t += 0.016; run(&mut sc, t, win) }).collect();
            report(&format!("SettingsExpander: {tag} animation"), &fr);
        }
    }
    // 加载圈页（3 个不确定 + 1 个确定）
    if let Some(p) = sc.page_of("ring1") {
        sc.show_page(p, &mk(t)); let _ = run(&mut sc, t, win);
        let fr: Vec<_> = (0..60).map(|_| { t += 0.016; run(&mut sc, t, win) }).collect();
        report("ProgressRing page: 1 s of animation", &fr);
    }
    // 文本框光标闪烁
    if let Some(p) = sc.page_of("t1") {
        sc.show_page(p, &mk(t)); let _ = run(&mut sc, t, win);
        let r = sc.items.iter().find(|it| it.id == "t2").map(|it| it.w_rect()).unwrap();
        sc.input(Input::Down(r.x + 20.0, r.bottom() - 10.0, 1), &mk(t)); sc.input(Input::Up(r.x + 20.0, r.bottom() - 10.0), &mk(t));
        let fr: Vec<_> = (0..20).map(|_| { t += 0.265; run(&mut sc, t, win) }).collect();
        report("TextBox: caret blink (5 s)", &fr);
    }
    // 对话框
    if let Some(p) = sc.page_of("show_dialog") {
        sc.show_page(p, &mk(t)); let _ = run(&mut sc, t, win);
        sc.open_dialog(&mk(t));
        let fr: Vec<_> = (0..30).map(|_| { t += 0.016; run(&mut sc, t, win) }).collect();
        report("ContentDialog: show animation", &fr);
    }
    // 导航窗格：展开模式（内容平移）与紧凑 / 最小浮层
    for (tag, ww) in [("expanded", win.0), ("compact", 900.0f32), ("minimal", 600.0)] {
        let mut sc = Scene::new(&info, false, false, vec![PALETTE_WIN11_DEFAULT], Theme::Light);
        sc.layout(&mk(1.0));
        let w2 = (ww, win.1);
        let _ = run(&mut sc, t, w2);
        for act in ["open", "close"] {
            sc.nav.toggle_pane(t, true);
            let fr: Vec<_> = (0..26).map(|_| { t += 0.016; run(&mut sc, t, w2) }).collect();
            report(&format!("NavigationView {tag}: pane {act}"), &fr);
        }
        let fr: Vec<_> = (0..40).map(|_| { t += 0.016; run(&mut sc, t, w2) }).collect();
        report(&format!("NavigationView {tag}: idle"), &fr);
    }
}

/// 增量正确性：完全模拟平台层——每一步只按 damage() 给出的区域重绘到持久帧缓冲上；
/// 然后与同一时刻重新整帧绘制的结果逐像素比较。覆盖悬停、点击、Expander、导航窗格（三种模式）、对话框、加载圈、光标闪烁。
fn verify_incremental(fonts: &Fonts) {
    let info = vec!["inc".to_string()];
    let (mut steps, mut bad) = (0u32, 0u32);
    for (theme, scale, case, ww) in [(Theme::Light, 1.0f32, "expanded", 0.0f32), (Theme::Dark, 1.5, "expanded", 0.0), (Theme::Light, 1.5, "compact", 900.0), (Theme::Dark, 1.0, "minimal", 600.0)] {
        let res = Res { theme, palette: PALETTE_WIN11_DEFAULT };
        let mk = |now: f64| Ctx { res: &res, fonts, scale, now, anim: true, blink_ms: 530 };
        let mut sc = Scene::new(&info, false, false, vec![PALETTE_WIN11_DEFAULT], theme);
        sc.layout(&mk(1.0));
        let w = if ww > 0.0 { ww } else { sc.size.0 };
        let (pw, ph) = ((w * scale).round() as u32, (sc.size.1 * scale).round() as u32);
        let win = (pw as f32 / scale, ph as f32 / scale);
        let mut frame = Canvas::new(pw, ph, scale);
        // 屏幕：平台层只把重绘区域从绘制画布（frame，区域外可能有残留）拷到窗口上
        let mut screen = vec![0u8; (pw * ph * 4) as usize];
        let mut step = |sc: &mut Scene, t: f64, tag: &str, steps: &mut u32, bad: &mut u32| {
            let cx = mk(t);
            let d = sc.damage(&cx, win);
            let copy = |frame: &Canvas, screen: &mut Vec<u8>, x0: u32, y0: u32, x1: u32, y1: u32| {
                let src = frame.pm.data();
                for y in y0..y1 { let o = ((y * pw + x0) * 4) as usize; let n = ((x1 - x0) * 4) as usize; screen[o..o + n].copy_from_slice(&src[o..o + n]); }
            };
            if d.full { frame.region = None; sc.paint_region(&mut frame, &cx, false, win); copy(&frame, &mut screen, 0, 0, pw, ph); }
            else {
                for r in &d.rects {
                    let (x0, y0) = ((r.x * scale).floor().max(0.0), (r.y * scale).floor().max(0.0));
                    let (x1, y1) = ((r.right() * scale).ceil().min(pw as f32), (r.bottom() * scale).ceil().min(ph as f32));
                    if x1 <= x0 || y1 <= y0 { continue; }
                    frame.region = Some(Rect::new(x0 / scale, y0 / scale, (x1 - x0) / scale, (y1 - y0) / scale));
                    sc.paint_region(&mut frame, &cx, false, win);
                    copy(&frame, &mut screen, x0 as u32, y0 as u32, x1 as u32, y1 as u32);
                }
                frame.region = None;
            }
            let mut full = Canvas::new(pw, ph, scale);
            sc.paint(&mut full, &cx, false);
            let (a, b) = (&screen[..], full.pm.data());
            let (mut n, mut md, mut bb) = (0u32, 0u32, (u32::MAX, u32::MAX, 0u32, 0u32));
            for i in (0..a.len()).step_by(4) {
                let dd = (0..4).map(|c| (a[i + c] as i32 - b[i + c] as i32).unsigned_abs()).max().unwrap();
                if dd > 0 { n += 1; md = md.max(dd); let (x, y) = ((i / 4) as u32 % pw, (i / 4) as u32 / pw); bb = (bb.0.min(x), bb.1.min(y), bb.2.max(x), bb.3.max(y)); }
            }
            *steps += 1;
            if n > 0 {
                *bad += 1;
                if *bad <= 15 { println!("  STALE {case} {tag} t={t:.3}: {n} px differ (max {md}) bbox ({},{})-({},{})", bb.0, bb.1, bb.2, bb.3); }
                if *bad == 1 { let mut sc2 = Canvas::new(pw, ph, scale); sc2.pm.data_mut().copy_from_slice(&screen); save(&sc2, std::path::Path::new("/tmp/stale_frame.png")); save(&full, std::path::Path::new("/tmp/stale_full.png")); }
                screen.copy_from_slice(full.pm.data()); // 纠正后继续，避免同一处重复报告
            }
        };
        let mut t = 2.0f64;
        step(&mut sc, t, "initial", &mut steps, &mut bad);
        for p in 0..sc.pages.len() {
            t += 0.016; sc.show_page(p, &mk(t)); step(&mut sc, t, &format!("page{p}"), &mut steps, &mut bad);
            let targets: Vec<Rect> = sc.items.iter().filter(|it| it.page == p && it.sample).map(|it| it.w_rect()).collect();
            for (k, r) in targets.iter().enumerate() {
                sc.input(Input::Move(r.x + r.w * 0.5, r.y + r.h * 0.5), &mk(t));
                for _ in 0..7 { t += 0.016; step(&mut sc, t, &format!("page{p} hover{k}"), &mut steps, &mut bad); }
            }
            sc.input(Input::Leave, &mk(t));
            for _ in 0..7 { t += 0.016; step(&mut sc, t, &format!("page{p} leave"), &mut steps, &mut bad); }
            let title = sc.pages[p].title;
            if title == "Expander" {
                for id in ["e1", "sx", "e1", "sx"] {
                    if let Some(r) = sc.items.iter().find(|it| it.id == id).map(|it| it.w_rect()) {
                        sc.input(Input::Down(r.x + 30.0, r.y + 20.0, 1), &mk(t)); sc.input(Input::Up(r.x + 30.0, r.y + 20.0), &mk(t));
                        for _ in 0..45 { t += 0.016; step(&mut sc, t, &format!("{id} toggle"), &mut steps, &mut bad); }
                    }
                }
            }
            if title == "ContentDialog" {
                sc.open_dialog(&mk(t));
                for _ in 0..40 { t += 0.016; step(&mut sc, t, "dialog show", &mut steps, &mut bad); }
                sc.input(Input::Key { vk: 0x1B, down: true, shift: false, ctrl: false }, &mk(t));
                for _ in 0..40 { t += 0.016; step(&mut sc, t, "dialog hide", &mut steps, &mut bad); }
            }
            if title == "ProgressRing" { for _ in 0..40 { t += 0.016; step(&mut sc, t, "rings", &mut steps, &mut bad); } }
            if title == "TextBox" {
                if let Some(r) = sc.items.iter().find(|it| it.id == "t2").map(|it| it.w_rect()) {
                    sc.input(Input::Down(r.x + 20.0, r.bottom() - 10.0, 1), &mk(t)); sc.input(Input::Up(r.x + 20.0, r.bottom() - 10.0), &mk(t));
                    for _ in 0..12 { t += 0.2; step(&mut sc, t, "caret", &mut steps, &mut bad); }
                    sc.input(Input::Down(win.0 - 4.0, win.1 - 4.0, 1), &mk(t)); sc.input(Input::Up(win.0 - 4.0, win.1 - 4.0), &mk(t));
                    t += 0.016; step(&mut sc, t, "blur", &mut steps, &mut bad);
                }
            }
        }
        // 导航窗格开合（当前模式）
        for k in 0..4 {
            sc.nav.toggle_pane(t, true);
            for _ in 0..30 { t += 0.016; step(&mut sc, t, &format!("pane toggle{k}"), &mut steps, &mut bad); }
        }
        // 选中项切换（指示条动画）：菜单项之间、到设置项
        let n = sc.nav.count();
        for target in [2usize, 4, n - 1, 1] {
            if sc.nav.select(target, t, true).is_some() { sc.page = target.min(sc.pages.len() - 1); }
            for _ in 0..45 { t += 0.016; step(&mut sc, t, &format!("select{target}"), &mut steps, &mut bad); }
        }
    }
    println!("incremental verify: {steps} steps, {bad} with stale pixels");
}

/// 增量正确性（改窗口尺寸）：模拟系统行为——窗口变大时旧内容保留、新露出的区域由 WM_PAINT 要求重画；其余只按 damage() 的区域重画。
fn verify_resize(fonts: &Fonts) {
    let info = vec!["resize".to_string()];
    let (mut steps, mut bad) = (0u32, 0u32);
    for (theme, scale) in [(Theme::Light, 1.0f32), (Theme::Dark, 1.5)] {
        let res = Res { theme, palette: PALETTE_WIN11_DEFAULT };
        let mk = |now: f64| Ctx { res: &res, fonts, scale, now, anim: true, blink_ms: 530 };
        for page in [0usize, 4, 7] {
            let mut sc = Scene::new(&info, false, false, vec![PALETTE_WIN11_DEFAULT], theme);
            sc.layout(&mk(1.0));
            sc.show_page(page, &mk(1.0));
            let (mut pw, mut ph) = ((1100.0 * scale) as u32, (560.0 * scale) as u32);
            let mut screen = vec![0u8; (pw * ph * 4) as usize];
            let mut t = 2.0f64;
            // 宽度先增后减（跨过 1008 与 641 两个阈值），高度同时增减
            let mut sizes: Vec<(u32, u32)> = Vec::new();
            for k in 0..12 { sizes.push(((1100.0 + 23.0 * k as f32) as u32, (560.0 + 11.0 * k as f32) as u32)); }
            for k in 0..40 { sizes.push(((1376.0 - 21.0 * k as f32) as u32, (692.0 - 7.0 * k as f32) as u32)); }
            for (i, (wd, hd)) in std::iter::once((1100u32, 560u32)).chain(sizes.into_iter()).enumerate() {
                let (nw, nh) = ((wd as f32 * scale) as u32, (hd as f32 * scale) as u32);
                let mut frame = Canvas::new(nw, nh, scale);
                let win = (nw as f32 / scale, nh as f32 / scale);
                let cx = mk(t);
                // 系统：新屏幕保留与旧屏幕重叠的部分
                let mut ns = vec![0u8; (nw * nh * 4) as usize];
                for y in 0..ph.min(nh) { let n = (pw.min(nw) * 4) as usize; let (so, d) = ((y * pw * 4) as usize, (y * nw * 4) as usize); ns[d..d + n].copy_from_slice(&screen[so..so + n]); }
                screen = ns;
                let copy = |frame: &Canvas, screen: &mut Vec<u8>, x0: u32, y0: u32, x1: u32, y1: u32| {
                    let src = frame.pm.data();
                    for y in y0..y1 { let o = ((y * nw + x0) * 4) as usize; let n = ((x1 - x0) * 4) as usize; screen[o..o + n].copy_from_slice(&src[o..o + n]); }
                };
                let mut paint = |sc: &mut Scene, frame: &mut Canvas, screen: &mut Vec<u8>, x0: u32, y0: u32, x1: u32, y1: u32| {
                    if x1 <= x0 || y1 <= y0 { return; }
                    frame.region = Some(Rect::new(x0 as f32 / scale, y0 as f32 / scale, (x1 - x0) as f32 / scale, (y1 - y0) as f32 / scale));
                    sc.paint_region(frame, &cx, false, win);
                    frame.region = None;
                    copy(frame, screen, x0, y0, x1, y1);
                };
                // 平台层 WM_SIZE：按变化区域重画
                let d = sc.damage(&cx, win);
                if d.full { paint(&mut sc, &mut frame, &mut screen, 0, 0, nw, nh); }
                else { for r in &d.rects { paint(&mut sc, &mut frame, &mut screen, (r.x * scale).floor().max(0.0) as u32, (r.y * scale).floor().max(0.0) as u32, ((r.right() * scale).ceil() as u32).min(nw), ((r.bottom() * scale).ceil() as u32).min(nh)); } }
                // 系统 WM_PAINT：新露出的右侧与下方
                if i > 0 {
                    paint(&mut sc, &mut frame, &mut screen, pw.min(nw), 0, nw, nh);
                    paint(&mut sc, &mut frame, &mut screen, 0, ph.min(nh), nw, nh);
                }
                let mut full = Canvas::new(nw, nh, scale);
                sc.paint(&mut full, &cx, false);
                let b = full.pm.data();
                let n = screen.iter().zip(b.iter()).filter(|(x, y)| x != y).count();
                steps += 1;
                if n > 0 { bad += 1; if bad <= 10 { println!("  STALE resize page{page} @{scale} {}x{} -> {}x{}: {n} bytes differ", pw, ph, nw, nh); } screen.copy_from_slice(b); }
                pw = nw; ph = nh; t += 0.016;
            }
        }
    }
    println!("resize verify: {steps} steps, {bad} with stale pixels");
}

/// 输入法内联组字截图：文本框获得焦点、插入点后有组字串 "z'm'y"（ATTR_INPUT）与部分已转换的 "怎么样"（ATTR_TARGET_CONVERTED）
fn ime_shot(fonts: &Fonts, out: &std::path::Path) {
    use fluent::controls::TextBox;
    for theme in [Theme::Light, Theme::Dark] {
        let scale = 1.5f32;
        let res = Res { theme, palette: PALETTE_WIN11_DEFAULT };
        let cx = Ctx { res: &res, fonts, scale, now: 10.0, anim: false, blink_ms: 0 };
        let tn = if theme == Theme::Light { "light" } else { "dark" };
        for (k, (comp, attrs)) in [("z'm'y", vec![0u8; 5]), ("怎么样", vec![1u8, 1, 1])].into_iter().enumerate() {
            let mut t = TextBox::new("", Some("Enter your name:"), "Hello ", 300.0);
            t.focused = true;
            t.comp = Some((comp.to_string(), attrs, comp.chars().count()));
            let (w, h) = t.measure(&cx);
            t.rect = Rect::new(8.0, 8.0, w, h);
            let mut cv = Canvas::new(((w + 16.0) * scale) as u32, ((h + 16.0) * scale) as u32, scale);
            cv.clear(res.brush("ApplicationPageBackgroundThemeBrush").and_then(|x| x.solid()).unwrap_or(0));
            t.paint(&mut cv, &cx);
            save(&cv, &out.join(format!("textbox_ime_{k}_{tn}_150.png")));
        }
    }
}

/// ToggleSwitch 状态矩阵：关 / 开 × Normal / PointerOver / Pressed / Disabled × 浅 / 深 × 100 / 150%
fn toggle_matrix(out: &std::path::Path, fonts: &Fonts) {
    use fluent::toggle::ToggleSwitch;
    for theme in [Theme::Light, Theme::Dark] {
        for scale in [1.0f32, 1.5] {
            let res = Res { theme, palette: PALETTE_WIN11_DEFAULT };
            let cx = Ctx { res: &res, fonts, scale, now: 100.0, anim: false, blink_ms: 0 };
            let tn = if theme == Theme::Light { "light" } else { "dark" };
            for on in [false, true] {
                for st in ["normal", "pointerover", "pressed", "disabled"] {
                    let mut t = ToggleSwitch::new(Some("Header"), on);
                    let (w, h) = t.measure(&cx);
                    t.rect = Rect::new(8.0, 8.0, w, h);
                    match st { "pointerover" => { t.input(&Input::Move(20.0, h - 4.0), &cx); } "pressed" => { t.input(&Input::Move(20.0, h - 4.0), &cx); t.input(&Input::Down(20.0, h - 4.0, 1), &cx); } "disabled" => t.enabled = false, _ => {} }
                    let mut cv = Canvas::new(((w + 16.0) * scale) as u32, ((h + 16.0) * scale) as u32, scale);
                    cv.clear(res.brush("ApplicationPageBackgroundThemeBrush").and_then(|x| x.solid()).unwrap_or(0));
                    let cx2 = Ctx { now: 200.0, ..cx };
                    t.paint(&mut cv, &cx2);
                    save(&cv, &out.join(format!("toggleswitch_{}_{st}_{tn}_{}.png", if on { "on" } else { "off" }, (scale * 100.0) as u32)));
                }
            }
        }
    }
}

/// 滚动截图：小窗口（内容超出视口）下滚动后、指针悬停在纵向滚动条上（展开）与离开后（细条）各一张，浅 / 深色 150%。
fn scroll_shot(fonts: &Fonts, out: &std::path::Path) {
    let info = vec!["scroll".to_string()];
    for theme in [Theme::Light, Theme::Dark] {
        let scale = 1.5f32;
        let res = Res { theme, palette: PALETTE_WIN11_DEFAULT };
        let mk = |now: f64| Ctx { res: &res, fonts, scale, now, anim: true, blink_ms: 530 };
        let mut sc = Scene::new(&info, false, false, vec![PALETTE_WIN11_DEFAULT], theme);
        sc.layout(&mk(1.0));
        let p = sc.page_of("e1").unwrap_or(0);
        sc.show_page(p, &mk(1.0));
        let (w, h) = (760.0f32, 380.0f32);
        let _ = frame(&mut sc, &mk(1.0), w, h);
        sc.input(Input::Move(w * 0.6, h * 0.6), &mk(2.0));
        sc.input(Input::Wheel(w * 0.6, h * 0.6, -2.0, false), &mk(2.0));
        let tn = if theme == Theme::Light { "light" } else { "dark" };
        let r = sc.vbar.rect;
        sc.input(Input::Move(r.x + r.w * 0.5, r.y + r.h * 0.5), &mk(2.1));
        println!("vbar rect {:?} expanded {} visible {}", r, sc.vbar.expanded, sc.vbar.visible);
        save(&frame(&mut sc, &mk(3.0), w, h), &out.join(format!("scroll_expanded_{tn}_150.png")));
        sc.input(Input::Move(w * 0.5, h * 0.5), &mk(3.1));
        save(&frame(&mut sc, &mk(3.9), w, h), &out.join(format!("scroll_collapsed_{tn}_150.png")));
        println!("{tn}: extent {:?} viewport {:?} scroll {:?} vbar {} hbar {}", sc.extent, sc.viewport, sc.scroll, sc.vbar.visible, sc.hbar.visible);
    }
}
fn main() {
    if let Some(m) = std::env::args().nth(1).filter(|a| a == "--verify-regions" || a == "--perf" || a == "--verify-incremental" || a == "--verify-resize") {
        let dir = std::env::var("FLUENT_FONT_DIR").ok().map(std::path::PathBuf::from);
        let fonts = Fonts::load(dir.as_deref());
        if m == "--perf" { perf(&fonts); } else if m == "--verify-incremental" { verify_incremental(&fonts); } else if m == "--verify-resize" { verify_resize(&fonts); } else { verify_regions(&fonts); }
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--scroll-shot") {
        let fonts = Fonts::load(std::env::var("FLUENT_FONT_DIR").ok().map(std::path::PathBuf::from).as_deref());
        let out = std::path::PathBuf::from(std::env::args().nth(2).unwrap_or_else(|| "scroll-out".into()));
        std::fs::create_dir_all(&out).ok();
        scroll_shot(&fonts, &out);
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--ime-shot") {
        let fonts = Fonts::load(std::env::var("FLUENT_FONT_DIR").ok().map(std::path::PathBuf::from).as_deref());
        let out = std::path::PathBuf::from(std::env::args().nth(2).unwrap_or_else(|| "ime-out".into()));
        std::fs::create_dir_all(&out).ok();
        ime_shot(&fonts, &out);
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--bench-nav") {
        let dir = std::env::var("FLUENT_FONT_DIR").ok().map(std::path::PathBuf::from);
        let fonts = Fonts::load(dir.as_deref());
        bench_nav(&fonts);
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--bench") {
        let dir = std::env::var("FLUENT_FONT_DIR").ok().map(std::path::PathBuf::from);
        let fonts = Fonts::load(dir.as_deref());
        bench(&fonts);
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--controls") {
        let out = std::path::PathBuf::from(std::env::args().nth(2).unwrap_or_else(|| "controls-out".into()));
        std::fs::create_dir_all(&out).expect("mkdir");
        let dir = std::env::var("FLUENT_FONT_DIR").ok().map(std::path::PathBuf::from);
        let fonts = Fonts::load(dir.as_deref());
        controls_matrix(&out, &fonts);
        nav_matrix(&out, &fonts);
        infobar_matrix(&out, &fonts);
        toggle_matrix(&out, &fonts);
        println!("controls matrix written to {} ({})", out.display(), fonts.summary);
        return;
    }
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "headless-out".into()));
    std::fs::create_dir_all(&out).expect("mkdir");
    let dir = std::env::var("FLUENT_FONT_DIR").ok().map(std::path::PathBuf::from);
    let fonts = Fonts::load(dir.as_deref());
    println!("fonts: {}", fonts.summary);
    emoji_sample(&out, &fonts);
    for theme in [Theme::Light, Theme::Dark] {
        for scale in [1.0f32, 1.25, 1.5, 2.0] {
            for states in [false, true] {
                let info = vec![format!("Headless · CPU tiny-skia · scale {:.0}% · {}", scale * 100.0, fonts.summary)];
                let mut sc = Scene::new(&info, false, false, vec![PALETTE_WIN11_DEFAULT, PALETTE_UPSTREAM_TEST], theme);
                let res = Res { theme, palette: PALETTE_WIN11_DEFAULT };
                let cx = Ctx { res: &res, fonts: &fonts, scale, now: 100.0, anim: false, blink_ms: 0 };
                sc.layout(&cx);
                if states { sc.demo_states(&cx); }
                let (w, h) = sc.size;
                let mut cv = Canvas::new((w * scale).ceil() as u32, (h * scale).ceil() as u32, scale);
                sc.paint(&mut cv, &cx, false);
                let name = format!("{}_{}{}.png", if theme == Theme::Light { "light" } else { "dark" }, (scale * 100.0).round() as u32, if states { "_states" } else { "" });
                save(&cv, &out.join(&name));
                println!("wrote {name} {}x{}", cv.pm.width(), cv.pm.height());
            }
        }
    }
    // 勾选绘制动画：NormalOffToNormalOn 段 13 帧（每帧 = 1/12 段长），放大 4 倍
    let (a, b) = (ACCEPT.marker("NormalOffToNormalOn_Start").unwrap(), ACCEPT.marker("NormalOffToNormalOn_End").unwrap());
    let res = Res { theme: Theme::Light, palette: PALETTE_WIN11_DEFAULT };
    let scale = 4.0f32;
    let mut cv = Canvas::new((13.0 * 28.0 * scale) as u32, (28.0 * scale) as u32, scale);
    cv.clear(res.brush("ApplicationPageBackgroundThemeBrush").and_then(|x| x.solid()).unwrap_or(0));
    let fill = res.brush("CheckBoxCheckBackgroundFillChecked").unwrap();
    let glyph = res.brush("CheckBoxCheckGlyphForegroundChecked").and_then(|x| x.solid()).unwrap_or(0);
    for f in 0..13 {
        let p = a + (b - a) * f as f32 / 12.0;
        let r = Rect::new(4.0 + f as f32 * 28.0, 4.0, 20.0, 20.0);
        if let Some(path) = fluent::geom::rounded_corners_path(r.deflate([0.5; 4]), [4.0; 4], None, true) { cv.fill_path(&path, &fill, r, tiny_skia::FillRule::Winding); }
        let ir = r.deflate([0.0, 1.0, 0.0, -1.0]);
        let k = ir.w / ACCEPT.size[0];
        let xf = cv.xf().pre_translate(ir.x, ir.y).pre_scale(k, k);
        ACCEPT.render(&mut cv, xf, p, glyph);
    }
    save(&cv, &out.join("checkbox_draw_animation_x4.png"));
    // ContentDialog（模态）：最终状态 + 显示动画逐帧
    let info = vec![format!("Headless · CPU tiny-skia · scale 150% · {}", fonts.summary)];
    for theme in [Theme::Light, Theme::Dark] {
        let tn = if theme == Theme::Light { "light" } else { "dark" };
        let res = Res { theme, palette: PALETTE_WIN11_DEFAULT };
        let scale = 1.5f32;
        let mk = |now: f64, anim: bool| Ctx { res: &res, fonts: &fonts, scale, now, anim, blink_ms: 0 };
        let mut sc = Scene::new(&info, false, false, vec![PALETTE_WIN11_DEFAULT], theme);
        sc.layout(&mk(10.0, false));
        let (w, h) = (sc.size.0, sc.size.1);
        sc.open_dialog(&mk(10.0, true));
        let mut cv = Canvas::new((w * scale).ceil() as u32, (h * scale).ceil() as u32, scale);
        sc.paint(&mut cv, &mk(20.0, true), false);
        save(&cv, &out.join(format!("dialog_{tn}_150.png")));
        if theme == Theme::Light {
            for (k, t) in [0.0f64, 0.030, 0.060, 0.083, 0.150, 0.250].iter().enumerate() {
                let mut sc = Scene::new(&info, false, false, vec![PALETTE_WIN11_DEFAULT], theme);
                sc.layout(&mk(10.0, false));
                sc.open_dialog(&mk(10.0, true));
                let mut cv = Canvas::new((w * scale).ceil() as u32, (h * scale).ceil() as u32, scale);
                sc.paint(&mut cv, &mk(10.0 + t, true), false);
                save(&cv, &out.join(format!("dialog_show_f{k}_{:03}ms.png", (t * 1000.0).round() as u32)));
            }
        }
    }
    // Expander：展开 / 折叠逐帧（e1，浅色 150%）
    {
        let res = Res { theme: Theme::Light, palette: PALETTE_WIN11_DEFAULT };
        let scale = 1.5f32;
        let mk = |now: f64, anim: bool| Ctx { res: &res, fonts: &fonts, scale, now, anim, blink_ms: 0 };
        for (tag, expand, times) in [("expand", true, [0.0f64, 0.05, 0.1, 0.167, 0.333, 0.6]), ("collapse", false, [0.0f64, 0.04, 0.08, 0.12, 0.167, 0.6])] {
            for (k, t) in times.iter().enumerate() {
                let mut sc = Scene::new(&info, false, false, vec![PALETTE_WIN11_DEFAULT], Theme::Light);
                let i = sc.items.iter().position(|it| it.id == "e1").unwrap();
                let pg = sc.page_of("e1").unwrap();
                sc.show_page(pg, &mk(0.0, false));
                if !expand { if let fluent::scene::W::Exp(x) = &mut sc.items[i].w { x.set_expanded(true, -100.0); } }
                sc.layout(&mk(9.0, true));
                {   // 先按初始状态绘制一帧，使 AnimatedIcon 进入初始状态（与真实运行一致），再切换
                    let (w0, h0) = sc.size;
                    let mut cv0 = Canvas::new((w0 * scale).ceil() as u32, (h0 * scale).ceil() as u32, scale);
                    sc.paint(&mut cv0, &mk(9.0, true), false);
                }
                if let fluent::scene::W::Exp(x) = &mut sc.items[i].w { x.set_expanded(expand, 10.0); }
                {   // 切换时刻的一帧（AnimatedIcon 在此开始播放过渡段）
                    sc.layout(&mk(10.0, true));
                    let (w0, h0) = sc.size;
                    let mut cv0 = Canvas::new((w0 * scale).ceil() as u32, (h0 * scale).ceil() as u32, scale);
                    sc.paint(&mut cv0, &mk(10.0, true), false);
                }
                sc.layout(&mk(10.0 + t, true));
                let (w, h) = sc.size;
                let mut cv = Canvas::new((w * scale).ceil() as u32, (h * scale).ceil() as u32, scale);
                sc.paint(&mut cv, &mk(10.0 + t, true), false);
                let r = sc.items[i].w_rect();
                let crop = (r.x * scale) as u32;
                let _ = crop;
                save(&cv, &out.join(format!("expander_{tag}_f{k}_{:03}ms.png", (t * 1000.0).round() as u32)));
            }
        }
    }
    // SettingsExpander：展开状态（浅色/深色 150%）
    for theme in [Theme::Light, Theme::Dark] {
        let tn = if theme == Theme::Light { "light" } else { "dark" };
        let res = Res { theme, palette: PALETTE_WIN11_DEFAULT };
        let scale = 1.5f32;
        let cx = Ctx { res: &res, fonts: &fonts, scale, now: 100.0, anim: false, blink_ms: 0 };
        let mut sc = Scene::new(&info, false, false, vec![PALETTE_WIN11_DEFAULT], theme);
        let i = sc.items.iter().position(|it| it.id == "sx").unwrap();
        let pg = sc.page_of("sx").unwrap();
        sc.show_page(pg, &cx);
        if let fluent::scene::W::Exp(x) = &mut sc.items[i].w { x.set_expanded(true, 0.0); }
        sc.layout(&cx);
        let (w, h) = sc.size;
        let mut cv = Canvas::new((w * scale).ceil() as u32, (h * scale).ceil() as u32, scale);
        sc.paint(&mut cv, &cx, false);
        let r = sc.items[i].w_rect();
        println!("settingsexpander rect {:?}", (r.x, r.y, r.w, r.h));
        save(&cv, &out.join(format!("settingsexpander_expanded_{tn}_150.png")));
    }
    nav_shell(&out, &fonts);
    // TextBox 右键菜单（无系统背景时的回退外观）
    for theme in [Theme::Light, Theme::Dark] {
        let res = Res { theme, palette: PALETTE_WIN11_DEFAULT };
        let cx = Ctx { res: &res, fonts: &fonts, scale: 1.5, now: 100.0, anim: false, blink_ms: 0 };
        use fluent::menu::{Cmd, Menu};
        let mut m = Menu::new(&[Cmd::Cut, Cmd::Copy, Cmd::Paste, Cmd::Undo, Cmd::SelectAll], false);
        m.layout(&cx);
        m.hover = Some(1);
        let mut cv = Canvas::new((m.size.0 * 1.5).ceil() as u32, (m.size.1 * 1.5).ceil() as u32, 1.5);
        m.paint(&mut cv, &cx, false);
        save(&cv, &out.join(format!("textbox_context_menu_{}_150.png", if theme == Theme::Light { "light" } else { "dark" })));
    }
    println!("wrote checkbox_draw_animation_x4.png (progress {a}..{b})");
}
