#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""build_icons.py —— 图标兼容方案的数据生成器。

问题：WinUI 模板里的字形图标（如 TextBox 删除按钮 &#xE894;）来自 Segoe Fluent Icons，该字体不允许随产品分发，
Win7 / 8.1 / 未装该字体的 Win10 / WinPE 上都没有。
方案（三级）：
  1) AnimatedVisual 图标（勾选、展开箭头、汉堡、设置、返回）→ 用 microsoft-ui-xaml 源码里的矢量几何（MIT），任何系统都与原版相同；
  2) 系统存在 Segoe Fluent Icons（Win11 自带）→ 运行时按文件路径读取原字形（不随包分发，与原版相同）；
  3) 否则 → 随包的 Fluent UI System Icons（微软官方 Fluent 2 图标，MIT）SVG 矢量，按设计尺寸挑选变体，CPU 光栅。
本脚本把 3) 所需的 SVG 逐条解析（含弧线→三次贝塞尔）为 Rust 数据；不使用其字体文件，因为字体版对每个字形做了高度归一化，
会丢失不同设计尺寸（12/16/20/24）之间的真实比例。
用法：python3 build_icons.py <fluentui-system-icons 根目录> <commit> <out.rs> <microsoft-ui-xaml 根目录>
SymbolIcon 码位：CSymbolIcon::ConvertSymbolValueToGlyph（dxaml/xcp/core/core/elements/icon.cpp）先把旧码位（Symbol 枚举值）
换成新码位再取字形；本脚本解析该 switch 生成 symbol_glyph()，MAP 里属于 Symbol 的条目按换后的码位登记。
"""
import sys, re, math, os, xml.etree.ElementTree as ET

ROOT, COMMIT, OUT, MUXC = sys.argv[1:5]
# (Segoe 码位, 使用位置, Fluent 资源目录, 文件名模板, 设计尺寸)
MAP = [
    (0xE894, 'TextBox_themeresources.xaml:246 GlyphElement Text', 'Dismiss', 'ic_fluent_dismiss_{}_regular.svg', [12, 16, 20, 24]),
    # TextCommandBarFlyout（StandardUICommand 的 Symbol，码位取自 EnumValueTable.g.h）
    # NavigationView 演示外壳页面图标（SymbolIcon，码位取自 EnumValueTable.g.h satSymbol：Play 57602、Accept 57611、Page2 57696、List 57676、Message 57695、Link 57703、Font 57733）
    (0xE102, 'Symbol.Play（演示页 Button）', 'Play', 'ic_fluent_play_{}_regular.svg', [12, 16, 20, 24]),
    (0xE10B, 'Symbol.Accept（演示页 CheckBox）', 'Checkmark', 'ic_fluent_checkmark_{}_regular.svg', [12, 16, 20, 24]),
    (0xE185, 'Symbol.Font（演示页 TextBox）', 'Text Font', 'ic_fluent_text_font_{}_regular.svg', [16, 20, 24]),
    (0xE160, 'Symbol.Page2（演示页 SettingsCard）', 'Document', 'ic_fluent_document_{}_regular.svg', [16, 20, 24]),
    (0xE14C, 'Symbol.List（演示页 Expander）', 'List', 'ic_fluent_list_{}_regular.svg', [16, 20, 24]),
    (0xE15F, 'Symbol.Message（演示页 ContentDialog）', 'Chat', 'ic_fluent_chat_{}_regular.svg', [12, 16, 20, 24]),
    (0xE167, 'Symbol.Link（演示页 HyperlinkButton）', 'Link', 'ic_fluent_link_{}_regular.svg', [12, 16, 20, 24]),
    (0xE117, 'Symbol.Sync 57623（演示页 ProgressRing）', 'Arrow Sync', 'ic_fluent_arrow_sync_{}_regular.svg', [16, 20]),
    (0xE171, 'Symbol.Important 57713（演示页 InfoBar）', 'Important', 'ic_fluent_important_{}_regular.svg', [16, 20]),
    (0xE10A, 'Symbol.Cancel 57610（InfoBarCloseButtonSymbol，InfoBar_themeresources.xaml:87）', 'Dismiss', 'ic_fluent_dismiss_{}_regular.svg', [12, 16, 20, 24]),
    # InfoBar 图标（InfoBar_themeresources.xaml:70-74）：系统字形是两层叠放——F136 底圆（严重性颜色）+ F13F/F13D/F13C/F13E 符号（反色）。
    # 回退时 F136 用实心圆；四个符号取"圆 + 镂空符号"实心图标中的镂空部分（去掉外接面积最大的外圈轮廓，见 INNER），叠放方式与系统字形相同。
    (0xF136, 'InfoBarIconBackgroundGlyph', 'Circle', 'ic_fluent_circle_{}_filled.svg', [16, 20]),
    (0xF13F, 'InfoBarInformationalIconGlyph', 'Info', 'ic_fluent_info_{}_filled.svg', [16, 20]),
    (0xF13D, 'InfoBarErrorIconGlyph', 'Dismiss Circle', 'ic_fluent_dismiss_circle_{}_filled.svg', [16, 20]),
    (0xF13C, 'InfoBarWarningIconGlyph', 'Error Circle', 'ic_fluent_error_circle_{}_filled.svg', [16, 20]),
    (0xF13E, 'InfoBarSuccessIconGlyph', 'Checkmark Circle', 'ic_fluent_checkmark_circle_{}_filled.svg', [16, 20]),
    (0xE16B, 'Symbol.Cut (EnumValueTable.g.h)', 'Cut', 'ic_fluent_cut_{}_regular.svg', [16, 20, 24]),
    (0xE16F, 'Symbol.Copy', 'Copy', 'ic_fluent_copy_{}_regular.svg', [16, 20, 24]),
    (0xE16D, 'Symbol.Paste', 'Clipboard Paste', 'ic_fluent_clipboard_paste_{}_regular.svg', [16, 20, 24]),
    (0xE10E, 'Symbol.Undo', 'Arrow Undo', 'ic_fluent_arrow_undo_{}_regular.svg', [16, 20, 24]),
    (0xE10D, 'Symbol.Redo', 'Arrow Redo', 'ic_fluent_arrow_redo_{}_regular.svg', [16, 20, 24]),
    (0xE14E, 'Symbol.SelectAll', 'Select All On', 'ic_fluent_select_all_on_{}_regular.svg', [16, 20, 24]),
    # SettingsCard 默认 ActionIcon（SettingsCard.cs:71 Glyph \ue974）与演示用 HeaderIcon
    (0xE974, 'SettingsCard.cs:71 ActionIcon Glyph', 'Chevron Right', 'ic_fluent_chevron_right_{}_regular.svg', [12, 16, 20, 24]),
    (0xE713, 'demo HeaderIcon (Setting)', 'Settings', 'ic_fluent_settings_{}_regular.svg', [16, 20, 24]),
    (0xE8A7, 'demo HeaderIcon (OpenInNewWindow)', 'Window New', 'ic_fluent_window_new_{}_regular.svg', [16, 20, 24]),
]
# 只取镂空符号的条目（去掉外圈轮廓）
INNER = {0xF13F, 0xF13D, 0xF13C, 0xF13E}
# 以 Symbol 枚举值登记的条目（SymbolIcon / SymbolIconSource）：码位经 symbol_glyph 转换
SYMBOLS = {0xE102, 0xE10B, 0xE185, 0xE160, 0xE14C, 0xE15F, 0xE167, 0xE117, 0xE171, 0xE10A, 0xE16B, 0xE16F, 0xE16D, 0xE10E, 0xE10D, 0xE14E}
ICON_CPP = 'dxaml/xcp/core/core/elements/icon.cpp'
_src = open(os.path.join(MUXC, ICON_CPP), encoding='utf-8-sig').read().splitlines()
_fn = next(i for i, l in enumerate(_src) if 'CSymbolIcon::ConvertSymbolValueToGlyph' in l)
CONV = {}
for _i in range(_fn, len(_src)):
    _m = re.search(r'case 0x([0-9A-Fa-f]+): return static_cast<WCHAR>\(0x([0-9A-Fa-f]+)\); // (\w+)', _src[_i])
    if _m: CONV[int(_m.group(1), 16)] = (int(_m.group(2), 16), _m.group(3), _i + 1)
    if _src[_i].rstrip() == '}' and CONV: break
NUM = re.compile(r'[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?')

class P:
    def __init__(s, d): s.d, s.i = d, 0
    def ws(s):
        while s.i < len(s.d) and s.d[s.i] in ' ,\t\r\n': s.i += 1
    def cmd(s):
        s.ws()
        if s.i < len(s.d) and s.d[s.i].isalpha():
            s.i += 1; return s.d[s.i - 1]
        return None
    def num(s):
        s.ws(); m = NUM.match(s.d, s.i)
        if not m: raise ValueError('number expected at: ' + s.d[s.i:s.i + 24])
        s.i = m.end(); return float(m.group(0))
    def flag(s):
        s.ws(); c = s.d[s.i]; s.i += 1
        if c not in '01': raise ValueError('flag')
        return c == '1'
    def more(s):
        s.ws(); return s.i < len(s.d) and not s.d[s.i].isalpha()

def quad(x0, y0, q, e):
    return (x0 + 2/3*(q[0]-x0), y0 + 2/3*(q[1]-y0), e[0] + 2/3*(q[0]-e[0]), e[1] + 2/3*(q[1]-e[1]), e[0], e[1])

def arc(x1, y1, rx, ry, rot, fa, fs, x2, y2):
    """SVG 1.1 附录 F.6：端点参数化 → 中心参数化，按 ≤90° 分段转三次贝塞尔。"""
    if (x1, y1) == (x2, y2): return []
    rx, ry = abs(rx), abs(ry)
    if rx == 0 or ry == 0: return [('L', (x2, y2))]
    ph = math.radians(rot); cp, sp = math.cos(ph), math.sin(ph)
    dx, dy = (x1 - x2) / 2, (y1 - y2) / 2
    x1p, y1p = cp*dx + sp*dy, -sp*dx + cp*dy
    lam = x1p*x1p/(rx*rx) + y1p*y1p/(ry*ry)
    if lam > 1: s = math.sqrt(lam); rx *= s; ry *= s
    num = rx*rx*ry*ry - rx*rx*y1p*y1p - ry*ry*x1p*x1p
    den = rx*rx*y1p*y1p + ry*ry*x1p*x1p
    co = math.sqrt(max(0.0, num/den)) if den else 0.0
    if fa == fs: co = -co
    cxp, cyp = co*rx*y1p/ry, -co*ry*x1p/rx
    cx, cy = cp*cxp - sp*cyp + (x1+x2)/2, sp*cxp + cp*cyp + (y1+y2)/2
    ang = lambda ux, uy, vx, vy: math.atan2(ux*vy - uy*vx, ux*vx + uy*vy)
    t1 = ang(1, 0, (x1p-cxp)/rx, (y1p-cyp)/ry)
    dt = ang((x1p-cxp)/rx, (y1p-cyp)/ry, (-x1p-cxp)/rx, (-y1p-cyp)/ry)
    if not fs and dt > 0: dt -= 2*math.pi
    elif fs and dt < 0: dt += 2*math.pi
    n = max(1, math.ceil(abs(dt)/(math.pi/2) - 1e-9)); d = dt/n; k = 4/3*math.tan(d/4)
    tr = lambda px, py: (cp*rx*px - sp*ry*py + cx, sp*rx*px + cp*ry*py + cy)
    out, t = [], t1
    for _ in range(n):
        c1, s1, c2, s2 = math.cos(t), math.sin(t), math.cos(t+d), math.sin(t+d)
        out.append(('C', tr(c1 - k*s1, s1 + k*c1) + tr(c2 + k*s2, s2 - k*c2) + tr(c2, s2)))
        t += d
    return out

def parse_path(d):
    p = P(d); figs = []; cur = None
    x = y = sx = sy = 0.0; lc = lq = None
    while True:
        c = p.cmd()
        if c is None: break
        rel, C, first = c.islower(), c.upper(), True
        while True:
            if C == 'Z':
                if cur: cur['closed'] = True; figs.append(cur); cur = None
                x, y = sx, sy; lc = lq = None
                break
            ox, oy = (x, y) if rel else (0.0, 0.0)
            if C == 'M':
                nx, ny = p.num() + ox, p.num() + oy
                if first:
                    if cur and cur['segs']: figs.append(cur)
                    cur = {'start': (nx, ny), 'segs': [], 'closed': False}; sx, sy = nx, ny
                else: cur['segs'].append(('L', (nx, ny)))
                x, y = nx, ny; lc = lq = None
            elif C == 'L':
                nx, ny = p.num() + ox, p.num() + oy; cur['segs'].append(('L', (nx, ny))); x, y = nx, ny; lc = lq = None
            elif C == 'H':
                nx = p.num() + (x if rel else 0.0); cur['segs'].append(('L', (nx, y))); x = nx; lc = lq = None
            elif C == 'V':
                ny = p.num() + (y if rel else 0.0); cur['segs'].append(('L', (x, ny))); y = ny; lc = lq = None
            elif C == 'C':
                a = [p.num() for _ in range(6)]; v = (a[0]+ox, a[1]+oy, a[2]+ox, a[3]+oy, a[4]+ox, a[5]+oy)
                cur['segs'].append(('C', v)); lc = (v[2], v[3]); x, y = v[4], v[5]; lq = None
            elif C == 'S':
                a = [p.num() for _ in range(4)]; c1 = (2*x - lc[0], 2*y - lc[1]) if lc else (x, y)
                v = (c1[0], c1[1], a[0]+ox, a[1]+oy, a[2]+ox, a[3]+oy); cur['segs'].append(('C', v)); lc = (v[2], v[3]); x, y = v[4], v[5]; lq = None
            elif C == 'Q':
                a = [p.num() for _ in range(4)]; q, e = (a[0]+ox, a[1]+oy), (a[2]+ox, a[3]+oy)
                cur['segs'].append(('C', quad(x, y, q, e))); lq = q; x, y = e; lc = None
            elif C == 'T':
                a = [p.num() for _ in range(2)]; q = (2*x - lq[0], 2*y - lq[1]) if lq else (x, y); e = (a[0]+ox, a[1]+oy)
                cur['segs'].append(('C', quad(x, y, q, e))); lq = q; x, y = e; lc = None
            elif C == 'A':
                rx, ry, rot = p.num(), p.num(), p.num(); fa, fs = p.flag(), p.flag(); ex, ey = p.num() + ox, p.num() + oy
                cur['segs'].extend(arc(x, y, rx, ry, rot, fa, fs, ex, ey)); x, y = ex, ey; lc = lq = None
            else:
                raise ValueError('unsupported command ' + c)
            first = False
            if not p.more(): break
            if C == 'M': C = 'L'
    if cur and cur['segs']: figs.append(cur)
    return figs

def f(v): s = repr(round(float(v), 5)); return s if ('.' in s or 'e' in s) else s + '.0'
o = ['// 自动生成（tools/build_icons.py）—— 请勿手改。',
     '// 来源：microsoft/fluentui-system-icons @ %s（MIT，Copyright (c) 2020 Microsoft Corporation），SVG 逐条转换。' % COMMIT,
     '#![allow(clippy::all)]', 'use crate::lottie::{Fig, Seg};',
     'pub struct IconPath { pub evenodd: bool, pub figs: &\'static [Fig] }',
     'pub struct Icon { pub segoe: char, pub file: &\'static str, pub size: f32, pub paths: &\'static [IconPath] }',
     'pub static ICONS: &[Icon] = &[']
count = 0
for cp, used_by, folder, tmpl, sizes in MAP:
    for sz in sizes:
        fn = tmpl.format(sz); path = os.path.join(ROOT, 'assets', folder, 'SVG', fn)
        if not os.path.exists(path): print('skip missing', fn); continue
        root = ET.parse(path).getroot()
        vb = [float(x) for x in root.attrib['viewBox'].split()]
        assert vb[0] == 0 and vb[1] == 0 and vb[2] == vb[3] == sz, (fn, vb)
        ps = []
        parsed = []
        for el in root.iter():
            if el.tag.endswith('}path') or el.tag == 'path':
                parsed.append((parse_path(el.attrib['d']), el.attrib.get('fill-rule') == 'evenodd' or el.attrib.get('clip-rule') == 'evenodd'))
        if cp in INNER:
            def area(fg):
                pts = [fg['start']] + [(v[-2], v[-1]) for t, v in fg['segs']] + [(v[i], v[i + 1]) for t, v in fg['segs'] if t == 'C' for i in (0, 2)]
                xs = [q[0] for q in pts]; ys = [q[1] for q in pts]
                return (max(xs) - min(xs)) * (max(ys) - min(ys))
            big = max(((pi, fi) for pi, (fgs, _) in enumerate(parsed) for fi in range(len(fgs))), key=lambda t: area(parsed[t[0]][0][t[1]]))
            parsed[big[0]] = ([fg for fi, fg in enumerate(parsed[big[0]][0]) if fi != big[1]], parsed[big[0]][1])
            parsed = [(fgs, eo) for fgs, eo in parsed if fgs]
        for figs, eo in parsed:
                fs_ = []
                for fg in figs:
                    segs = ', '.join(('Seg::Line([%s, %s])' % (f(v[0]), f(v[1]))) if t == 'L' else ('Seg::Cubic([%s])' % ', '.join(f(x) for x in v)) for t, v in fg['segs'])
                    fs_.append('Fig { start: [%s, %s], closed: %s, segs: &[%s] }' % (f(fg['start'][0]), f(fg['start'][1]), 'true' if fg['closed'] else 'false', segs))
                ps.append('IconPath { evenodd: %s, figs: &[%s] }' % ('true' if eo else 'false', ', '.join(fs_)))
        key, note = cp, ''
        if cp in SYMBOLS and cp in CONV:
            key = CONV[cp][0]; note = '（Symbol 0x%04X → 0x%04X，icon.cpp:%d）' % (cp, key, CONV[cp][2])
        if cp in INNER: note += '（只取镂空符号，去掉外圈）'
        o.append('    // U+%04X ← %s%s ；%s/SVG/%s' % (key, used_by, note, folder, fn))
        o.append('    Icon { segoe: \'\\u{%x}\', file: "%s", size: %s, paths: &[%s] },' % (key, fn, f(sz), ', '.join(ps)))
        count += 1
o += ['];',
      '/// 选设计尺寸最接近渲染字号的变体（相等时取较小者）。',
      'pub fn find(segoe: char, size: f32) -> Option<&\'static Icon> {',
      '    ICONS.iter().filter(|i| i.segoe == segoe).min_by(|a, b| ((a.size - size).abs(), a.size).partial_cmp(&((b.size - size).abs(), b.size)).unwrap())',
      '}',
      '/// SymbolIcon：Symbol 枚举值 → 实际取用的字形码位（CSymbolIcon::ConvertSymbolValueToGlyph，%s:%d 起，%d 项；表外的值原样使用）。' % (ICON_CPP, _fn + 1, len(CONV)),
      'pub fn symbol_glyph(sym: char) -> char {',
      '    static T: &[(u16, u16)] = &[%s];' % ', '.join('(0x%04X, 0x%04X)' % (k, v[0]) for k, v in sorted(CONV.items())),
      '    let v = sym as u32;',
      '    if v > 0xFFFF { return sym; }',
      '    match T.binary_search_by_key(&(v as u16), |e| e.0) { Ok(i) => char::from_u32(T[i].1 as u32).unwrap_or(sym), Err(_) => sym }',
      '}']
open(OUT, 'w').write('\n'.join(o) + '\n')
print('icons:', count)
