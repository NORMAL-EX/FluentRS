#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""extract_tokens.py —— 从钉死版本的 microsoft-ui-xaml 源码提取 WinUI 3 资源、样式与视觉状态，生成 Rust 数据表。

规则（与需求一致）：组件库中出现的样式数值一律来自本脚本输出，每个值都带"文件:行@commit"出处，禁止手写。
用法：python3 extract_tokens.py <muxc根目录> <commit> <输出.rs> <出处报告.md>
"""
import sys, re, xml.parsers.expat

MUXC, COMMIT, OUT_RS, OUT_MD = sys.argv[1:5]
CS = 'controls/dev/CommonStyles/'
import os
CTK_SETTINGSCARD = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', 'upstream', 'ctk', 'SettingsCard.xaml'))
CTK_SETTINGSEXPANDER = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', 'upstream', 'ctk', 'SettingsExpander.xaml'))
# 查找优先级：XamlControlsResources（控件库合并字典）在前，框架 generic.xaml 兜底。
CONTROL_FILES = [CS + f for f in [
    'Common_themeresources_any.xaml', 'Common_themeresources.xaml', 'CornerRadius_themeresources.xaml',
    'Button_themeresources.xaml', 'CheckBox_themeresources.xaml', 'TextBox_themeresources.xaml',
    'TextControlsCommon_themeresources.xaml', 'TextBlock_themeresources.xaml']] + ['controls/dev/CommandBarFlyout/CommandBarFlyout_themeresources.xaml', 'controls/dev/Materials/Acrylic/AcrylicBrush_themeresources.xaml', CS + 'ContentDialog_themeresources.xaml', CTK_SETTINGSCARD, 'controls/dev/Expander/Expander_themeresources.xaml', 'controls/dev/Expander/Expander.xaml', CS + 'ToggleButton_themeresources.xaml', CTK_SETTINGSEXPANDER, 'controls/dev/SplitView/SplitView_themeresources.xaml', 'controls/dev/NavigationView/NavigationView_themeresources.xaml', 'controls/dev/NavigationView/NavigationView.xaml',
    'controls/dev/NavigationView/NavigationBackButton_themeresources.xaml', 'controls/dev/NavigationView/NavigationBackButton.xaml',
    CS + 'HyperlinkButton_themeresources.xaml', CS + 'ScrollBar_themeresources.xaml', CS + 'ScrollViewer_themeresources.xaml',
    'controls/dev/ProgressRing/ProgressRing_themeresources.xaml', 'controls/dev/ProgressRing/ProgressRing.xaml',
    'controls/dev/InfoBar/InfoBar_themeresources.xaml', 'controls/dev/InfoBar/InfoBar.xaml', CS + 'AppBarButton_themeresources.xaml', CS + 'ToggleSwitch_themeresources.xaml']
GENERIC = 'dxaml/xcp/dxaml/themes/generic.xaml'
# Windows Community Toolkit（MIT）SettingsCard：CommunityToolkit/Windows @ 656fd357 components/SettingsControls/src/SettingsCard/SettingsCard.xaml
import os
CTK_SETTINGSCARD = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', 'upstream', 'ctk', 'SettingsCard.xaml'))
THEMES = [('LIGHT', 'Light'), ('DARK', 'Default')]   # WinUI 中 "Default" 主题字典即深色
STYLES = [
    ('BUTTON_DEFAULT', 'DefaultButtonStyle'),
    ('BUTTON_ACCENT', 'AccentButtonStyle'),
    ('CONTENT_DIALOG', 'DefaultContentDialogStyle'),
    ('SETTINGS_CARD', 'DefaultSettingsCardStyle'),
    ('EXPANDER', 'DefaultExpanderStyle'),
    ('EXPANDER_HEADER_DOWN', 'ExpanderHeaderDownStyle'),
    ('TOGGLEBUTTON_DEFAULT', 'DefaultToggleButtonStyle'),
    ('SETTINGS_EXPANDER', 'DefaultSettingsExpanderStyle'),
    ('SETTINGS_EXPANDER_ITEM', 'DefaultSettingsExpanderItemStyle'),
    ('SETTINGS_EXPANDER_ITEM_CLICKABLE', 'ClickableSettingsExpanderItemStyle'),
    ('SETTINGS_EXPANDER_EXPANDER', 'SettingsExpanderExpanderStyle'),
    ('SETTINGS_EXPANDER_HEADER_DOWN', 'SettingsExpanderHeaderDownStyle'),
    ('NAVVIEW', '@controls:NavigationView'),
    ('NAVVIEW_ITEM', '@controls:NavigationViewItem'),
    ('NAV_ITEM_PRESENTER_LEFT', 'MUX_NavigationViewItemPresenterStyleWhenOnLeftPane'),
    ('NAV_PANE_TOGGLE', 'PaneToggleButtonStyle'),
    ('SPLITVIEW', 'DefaultSplitViewStyle'),
    ('NAV_BACK_BUTTON', 'NavigationBackButtonNormalStyle'),
    ('NAV_HEADER', 'NavigationViewTitleHeaderContentControlTextStyle'),
    ('HYPERLINK_BUTTON', 'DefaultHyperlinkButtonStyle'),
    ('SCROLLBAR', 'DefaultScrollBarStyle'),
    ('SCROLLVIEWER', 'DefaultScrollViewerStyle'),
    ('PROGRESS_RING', '@controls:ProgressRing'),
    ('INFOBAR', '@controls:InfoBar'),
    ('INFOBAR_CLOSE_BUTTON', 'InfoBarCloseButtonStyle'),
    ('TOGGLESWITCH', 'DefaultToggleSwitchStyle'),
    ('CBF_APPBARBUTTON_BASE', 'CommandBarFlyoutAppBarButtonStyleBase'),
    ('CBF_APPBARBUTTON', 'CommandBarFlyoutAppBarButtonStyle'),
    ('CBF_OVERFLOW_PRESENTER', 'CommandBarFlyoutCommandBarOverflowPresenterStyle'),
    ('CHECKBOX_DEFAULT', 'DefaultCheckBoxStyle'),
    ('TEXTBOX_DEFAULT', 'DefaultTextBoxStyle'),
    ('TEXTBOX_DELETE_BUTTON', 'DeleteButtonStyle'),
    ('TEXT_BASE', 'BaseTextBlockStyle'),
    ('TEXT_BODY', 'BodyTextBlockStyle'),
    ('TEXT_BODY_STRONG', 'BodyStrongTextBlockStyle'),
    ('TEXT_CAPTION', 'CaptionTextBlockStyle'),
    ('TEXT_SUBTITLE', 'SubtitleTextBlockStyle'),
    ('TEXT_TITLE', 'TitleTextBlockStyle'),
]


class Node:
    __slots__ = ('tag', 'attrs', 'children', 'line', 'text', 'parent', 'file')


def parse(rel):
    path = rel if rel.startswith('/') else MUXC + '/' + rel
    doc = Node(); doc.tag = '#doc'; doc.attrs = {}; doc.children = []; doc.line = 0; doc.text = ''; doc.parent = None; doc.file = rel
    stack = [doc]
    p = xml.parsers.expat.ParserCreate()

    def start(tag, attrs):

        tag = tag[4:] if tag.startswith('win:') else tag  # SettingsCard.xaml 用 win: 前缀（win:Grid.BackgroundTransition 等）
        n = Node(); n.tag = tag; n.attrs = attrs; n.children = []; n.line = p.CurrentLineNumber; n.text = ''
        n.parent = stack[-1]; n.file = rel
        stack[-1].children.append(n); stack.append(n)

    def end(tag):
        stack.pop()

    def chars(d):
        stack[-1].text += d

    p.StartElementHandler = start; p.EndElementHandler = end; p.CharacterDataHandler = chars
    p.Parse(open(path, 'rb').read(), True)
    return doc.children[0]


class Dict:
    def __init__(self, rel):
        self.rel = rel
        self.root = parse(rel)
        self.themes = {}
        self.direct = {}
        for ch in self.root.children:
            if ch.tag == 'ResourceDictionary.ThemeDictionaries':
                for td in ch.children:
                    if td.tag == 'ResourceDictionary':
                        self.themes[td.attrs.get('x:Key')] = {c.attrs['x:Key']: c for c in td.children if 'x:Key' in c.attrs}
            elif 'x:Key' in ch.attrs:
                self.direct[ch.attrs['x:Key']] = ch


DICTS = [Dict(f) for f in CONTROL_FILES]
GEN = Dict(GENERIC)
ORDER = DICTS + [GEN]
DUPES = []


def find(key, theme):
    hits = []
    for d in ORDER:
        if key in d.direct:
            hits.append(d.direct[key])
        elif key in d.themes.get(theme, {}):
            hits.append(d.themes[theme][key])
    ctl_hits = [h for h in hits if h.file != GENERIC]
    if len(ctl_hits) > 1:
        DUPES.append((key, theme, [f'{h.file}:{h.line}' for h in ctl_hits]))
    return hits[0] if hits else None


MARKUP = re.compile(r'^\{(ThemeResource|StaticResource|TemplateBinding|Binding|x:Null|CustomResource)\s*([^}]*)\}$')
ACCENTS = {'SystemAccentColor': 'Base', 'SystemAccentColorLight1': 'Light1', 'SystemAccentColorLight2': 'Light2',
           'SystemAccentColorLight3': 'Light3', 'SystemAccentColorDark1': 'Dark1', 'SystemAccentColorDark2': 'Dark2',
           'SystemAccentColorDark3': 'Dark3'}
NAMED_COLORS = {'Transparent': 0x00FFFFFF, 'White': 0xFFFFFFFF, 'Black': 0xFF000000}


def src(n):
    return f'{n.file.split("/")[-1]}:{n.line}'


def parse_color_lit(s):
    s = s.strip()
    if s in NAMED_COLORS:
        return NAMED_COLORS[s]
    if s.startswith('#'):
        h = s[1:]
        if len(h) == 6:
            h = 'FF' + h
        if len(h) == 8:
            return int(h, 16)
    raise ValueError('bad color ' + s)


def floats(s):
    return [float(x) for x in re.split(r'[,\s]+', s.strip()) if x]


def thickness(s):
    v = floats(s)
    if len(v) == 1: return [v[0]] * 4
    if len(v) == 2: return [v[0], v[1], v[0], v[1]]
    if len(v) == 4: return v
    raise ValueError(s)


def corner(s):
    v = floats(s)
    if len(v) == 1: return [v[0]] * 4
    if len(v) == 4: return v
    raise ValueError(s)


def color_expr(expr, theme, trail):
    m = MARKUP.match(expr.strip())
    if m:
        key = m.group(2).strip()
        if key in ACCENTS:
            return ('accent', ACCENTS[key])
        r = resolve(key, theme, trail)
        if r['t'] == 'color': return r['c']
        if r['t'] == 'ext': return ('sys', key)
        raise ValueError(f'color ref {key} -> {r}')
    return ('lit', parse_color_lit(expr))


def resolve(key, theme, trail=None, depth=0):
    if trail is None: trail = []
    if key in ACCENTS:
        return {'t': 'color', 'c': ('accent', ACCENTS[key]), 'trail': trail}
    n = find(key, theme)
    if n is None:
        return {'t': 'ext', 'name': key, 'trail': trail}
    trail.append(src(n))
    tag, a = n.tag, n.attrs
    if tag in ('StaticResource', 'ThemeResource'):
        return resolve(a['ResourceKey'], theme, trail, depth + 1)
    if tag == 'Color':
        return {'t': 'color', 'c': ('lit', parse_color_lit(n.text)), 'trail': trail}
    if tag == 'SolidColorBrush':
        c = color_expr(a.get('Color', '#00000000'), theme, trail)
        return {'t': 'solid', 'c': c, 'op': float(a.get('Opacity', '1')), 'trail': trail}
    if tag == 'LinearGradientBrush':
        g = {'t': 'grad', 'abs': a.get('MappingMode', 'RelativeToBoundingBox') == 'Absolute',
             'start': floats(a.get('StartPoint', '0,0')), 'end': floats(a.get('EndPoint', '1,1')),
             'op': float(a.get('Opacity', '1')), 'stops': [], 'rel': None, 'trail': trail}
        for ch in n.children:
            items = ch.children if ch.tag.endswith('.GradientStops') else ([ch] if ch.tag == 'GradientStop' else [])
            for gs in items:
                if gs.tag == 'GradientStop':
                    g['stops'].append((float(gs.attrs.get('Offset', '0')), color_expr(gs.attrs['Color'], theme, trail)))
            if ch.tag.endswith('.RelativeTransform'):
                for t in ch.children:
                    if t.tag == 'ScaleTransform':
                        g['rel'] = [float(t.attrs.get(k, d)) for k, d in
                                    (('ScaleX', '1'), ('ScaleY', '1'), ('CenterX', '0'), ('CenterY', '0'))]
                    else:
                        raise ValueError('unsupported RelativeTransform ' + t.tag + ' in ' + key)
        return g
    if tag in ('AcrylicBrush', 'controls:AcrylicBrush', 'media:AcrylicBrush'):
        g = {'t': 'acrylic', 'tint': color_expr(a.get('TintColor', '#00000000'), theme, trail), 'tint_op': float(a.get('TintOpacity', '1')),
             'lum': float(a['TintLuminosityOpacity']) if 'TintLuminosityOpacity' in a else None,
             'fallback': color_expr(a.get('FallbackColor', '#00000000'), theme, trail), 'always_fallback': a.get('AlwaysUseFallback', 'False') == 'True', 'trail': trail}
        return g
    if tag in ('x:Double', 'x:Int32'):
        return {'t': 'num', 'v': float(n.text.strip()), 'trail': trail}
    if tag == 'x:Boolean':
        return {'t': 'bool', 'v': n.text.strip().lower() == 'true', 'trail': trail}
    if tag == 'x:String':
        return {'t': 'str', 'v': n.text, 'trail': trail}
    if tag == 'Thickness':
        return {'t': 'thick', 'v': thickness(n.text), 'trail': trail}
    if tag == 'CornerRadius':
        return {'t': 'corner', 'v': corner(n.text), 'trail': trail}
    if tag == 'GridLength':  # 像素值 → num（ContentDialogButtonSpacing 等）；Auto / * → str
        t = n.text.strip()
        try:
            return {'t': 'num', 'v': float(t), 'trail': trail}
        except ValueError:
            return {'t': 'str', 'v': t, 'trail': trail}
    if tag in ('FontFamily', 'FontWeight', 'x:TimeSpan', 'Duration', 'Symbol'):  # Symbol：枚举名（如 InfoBarCloseButtonSymbol = Cancel）
        return {'t': 'str', 'v': n.text.strip(), 'trail': trail}
    return {'t': 'unsupported', 'tag': tag, 'trail': trail}


# ---------- 样式 / 模板 / 视觉状态 ----------
def find_style(key):
    for d in ORDER:
        stack = [d.root]
        while stack:
            n = stack.pop()
            if n.tag == 'Style' and (n.attrs.get('x:Key') == key or n.attrs.get('x:Name') == key):
                return n
            # 隐式样式：键写作 '@TargetType'（无 x:Key，如 NavigationView.xaml:3 <Style TargetType="controls:NavigationView">）
            if key.startswith('@') and n.tag == 'Style' and 'x:Key' not in n.attrs and n.attrs.get('TargetType') == key[1:] and any(c.tag in ('Setter', 'Style.Setters') for c in n.children):
                return n
            stack.extend(n.children)
    return None


def attr_text(n):
    return n.attrs.get('Value') if 'Value' in n.attrs else None


def collect_style(key):
    st = find_style(key)
    if st is None:
        raise SystemExit('style not found: ' + key)
    setters, template = [], None
    kids = []
    for ch in st.children:
        kids.extend(ch.children if ch.tag == 'Style.Setters' else [ch])
    for ch in kids:
        if ch.tag == 'Setter':
            v = ch.attrs.get('Value')
            if v is None:
                for sv in ch.children:
                    if sv.tag == 'Setter.Value':
                        for t in sv.children:
                            if t.tag == 'ControlTemplate':
                                template = t
                        v = '<element>'
            setters.append((ch.attrs['Property'], v, ch.line))
    based = st.attrs.get('BasedOn')
    if based:
        m = MARKUP.match(based)
        based = m.group(2).strip() if m else based
    return st, setters, template, based


def walk(n):
    yield n
    for c in n.children:
        yield from walk(c)


def prop_elements(n):
    out = []
    for ch in n.children:
        if '.' in ch.tag and ch.tag.split('.')[0] == n.tag and len(ch.children) == 1 and ch.children[0].attrs:
            inner = ch.children[0]
            out.append((ch.tag.split('.', 1)[1], inner.tag + ':' + ';'.join(f'{k}={v}' for k, v in inner.attrs.items())))
    return out


def collect_template(t):
    named, groups = [], []
    for n in walk(t):
        nm = n.attrs.get('x:Name') or n.attrs.get('Name')
        if nm and n.tag not in ('VisualState', 'VisualStateGroup'):
            attrs = [(k, v) for k, v in n.attrs.items() if k not in ('x:Name', 'Name')] + prop_elements(n)
            named.append((nm, n.tag, attrs, n.line))
        if n.tag == 'VisualStateGroup':
            states = []
            for vs in n.children:
                if vs.tag != 'VisualState':
                    continue
                anims, vsetters = [], []
                for part in [p2 for p1 in vs.children for p2 in (p1.children if p1.tag == 'VisualState.Storyboard' else [p1])]:
                    if part.tag == 'Storyboard':
                        for an in part.children:
                            tgt, prop = an.attrs.get('Storyboard.TargetName', ''), an.attrs.get('Storyboard.TargetProperty', '')
                            if an.tag in ('ObjectAnimationUsingKeyFrames', 'DoubleAnimationUsingKeyFrames', 'ColorAnimationUsingKeyFrames'):
                                frames = [(kf.tag, kf.attrs.get('KeyTime', ''), kf.attrs.get('Value', ''), kf.attrs.get('KeySpline', ''))
                                          for kf in an.children]
                            elif an.tag in ('DoubleAnimation', 'ColorAnimation'):
                                frames = [('To', an.attrs.get('Duration', '0'), an.attrs.get('To', ''), '')]
                            else:
                                frames = [('?' + an.tag, '', '', '')]
                            anims.append((an.tag, tgt, prop, frames, an.line))
                    elif part.tag == 'VisualState.Setters':
                        for s in part.children:
                            vsetters.append((s.attrs.get('Target', ''), s.attrs.get('Value', '')))
                states.append((vs.attrs.get('x:Name', ''), vs.line, anims, vsetters))
            groups.append((n.attrs.get('x:Name', ''), states))
    return named, groups


def collect_localres(t):
    """模板元素的局部 ResourceDictionary：(所属元素, 主题字典键, 资源键, 值表达式, 行号)。只收别名项（StaticResource/ThemeResource ResourceKey=）。"""
    out = []
    for n in walk(t):
        if not n.tag.endswith('.Resources') or n.parent is None:
            continue
        owner = n.parent.attrs.get('x:Name') or n.parent.attrs.get('Name') or n.parent.tag
        for rd in n.children:
            for td_holder in rd.children:
                if td_holder.tag != 'ResourceDictionary.ThemeDictionaries':
                    continue
                for td in td_holder.children:
                    theme = td.attrs.get('x:Key', '')
                    for e in td.children:
                        if e.tag in ('StaticResource', 'ThemeResource') and 'x:Key' in e.attrs and 'ResourceKey' in e.attrs:
                            out.append((owner, theme, e.attrs['x:Key'], '{%s %s}' % (e.tag, e.attrs['ResourceKey']), e.line))
    return out


REF = re.compile(r'\{(?:ThemeResource|StaticResource)\s+([A-Za-z0-9_]+)\}')
refs = set()
style_out = []
for rust_name, key in STYLES:
    st, setters, tpl, based = collect_style(key)
    named, groups = collect_template(tpl) if tpl is not None else ([], [])
    lres = collect_localres(tpl) if tpl is not None else []
    style_out.append((rust_name, key, st, setters, named, groups, based, lres))
    refs.update(REF.findall(' '.join(v for _, _, _, v, _ in lres)))
    blob = ' '.join([s[1] or '' for s in setters] + [v for _, _, at, _ in named for _, v in at] +
                    [f[2] for _, sts in groups for s in sts for a in s[2] for f in a[3]] +
                    [v for _, sts in groups for s in sts for _, v in s[3]])
    refs.update(REF.findall(blob))

root_keys = set()
for d in DICTS:
    root_keys.update(d.direct.keys())
    for t in d.themes.values():
        root_keys.update(t.keys())
root_keys.update(refs)
root_keys.update(['ApplicationPageBackgroundThemeBrush', 'SolidBackgroundFillColorBaseBrush',
                  'SystemControlFocusVisualPrimaryBrush', 'SystemControlFocusVisualSecondaryBrush',
                  'ContentControlThemeFontFamily', 'ControlContentThemeFontSize', 'SymbolThemeFontFamily'])


# ---------- 输出 Rust ----------
def disp(path):
    """输出用路径：仓库内文件（upstream/ctk）写相对路径，使生成结果与工作区位置无关"""
    root = os.path.abspath(os.path.join(os.path.dirname(__file__), '..'))
    return os.path.relpath(path, root) if os.path.isabs(path) else path


def rs_str(s):
    out = []
    for ch in s:
        o = ord(ch)
        if ch == '\\': out.append('\\\\')
        elif ch == '"': out.append('\\"')
        elif 32 <= o < 127: out.append(ch)
        else: out.append('\\u{%x}' % o)
    return '"' + ''.join(out) + '"'


def rs_f(x):
    s = repr(float(x))
    return s if ('.' in s or 'e' in s or 'inf' in s) else s + '.0'


def rs_c(c):
    k, v = c
    if k == 'lit': return 'C::Lit(0x%08X)' % v
    if k == 'accent': return 'C::Accent(Acc::%s)' % v
    return 'C::Sys(%s)' % rs_str(v)


def rs_val(r):
    t = r['t']
    if t == 'color': return 'R::Color(%s)' % rs_c(r['c'])
    if t == 'solid': return 'R::Solid(%s, %s)' % (rs_c(r['c']), rs_f(r['op']))
    if t == 'grad':
        rel = 'None' if r['rel'] is None else 'Some([%s])' % ', '.join(rs_f(x) for x in r['rel'])
        stops = ', '.join('(%s, %s)' % (rs_f(o), rs_c(c)) for o, c in r['stops'])
        return ('R::Grad(&Grad { absolute: %s, start: [%s], end: [%s], opacity: %s, rel: %s, stops: &[%s] })' %
                ('true' if r['abs'] else 'false', ', '.join(rs_f(x) for x in r['start']),
                 ', '.join(rs_f(x) for x in r['end']), rs_f(r['op']), rel, stops))
    if t == 'num': return 'R::Num(%s)' % rs_f(r['v'])
    if t == 'bool': return 'R::Bool(%s)' % ('true' if r['v'] else 'false')
    if t == 'str': return 'R::Str(%s)' % rs_str(r['v'])
    if t == 'thick': return 'R::Thick([%s])' % ', '.join(rs_f(x) for x in r['v'])
    if t == 'corner': return 'R::Corner([%s])' % ', '.join(rs_f(x) for x in r['v'])
    if t == 'ext': return 'R::Ext(%s)' % rs_str(r['name'])
    if t == 'acrylic': return 'R::Acrylic(&Acrylic { tint: %s, tint_opacity: %s, luminosity: %s, fallback: %s, always_fallback: %s })' % (rs_c(r['tint']), rs_f(r['tint_op']), ('Some(%s)' % rs_f(r['lum'])) if r['lum'] is not None else 'None', rs_c(r['fallback']), 'true' if r['always_fallback'] else 'false')
    return 'R::Unsupported(%s)' % rs_str(r.get('tag', '?'))


L = []
L.append('// 此文件由 tools/extract_tokens.py 自动生成 —— 请勿手改。')
L.append('// 唯一依据：microsoft-ui-xaml @ %s' % COMMIT)
L.append('// 每条资源后的注释是解析链（文件:行），即该值的出处。')
L.append('#![allow(dead_code, clippy::all)]')
L.append('use crate::res::*;')
L.append('pub const UPSTREAM_COMMIT: &str = %s;' % rs_str(COMMIT))
md = ['# 资源出处报告（自动生成）', '', '上游：microsoft-ui-xaml @ `%s`' % COMMIT, '',
      '| Key | 主题 | 值 | 解析链（文件:行） |', '|---|---|---|---|']
stats = {}
for rust_name, theme in THEMES:
    rows = []
    for key in sorted(root_keys):
        r = resolve(key, theme)
        if r['t'] == 'unsupported':
            continue
        rows.append((key, r))
        stats[r['t']] = stats.get(r['t'], 0) + 1
        md.append('| %s | %s | `%s` | %s |' % (key, rust_name, rs_val(r).replace('|', '/'), ' → '.join(r['trail']) or '外部(运行时)'))
    L.append('pub static RES_%s: &[(&str, R)] = &[' % rust_name)
    for key, r in rows:
        L.append('    (%s, %s), // %s' % (rs_str(key), rs_val(r), ' -> '.join(r['trail']) or 'external'))
    L.append('];')


def rs_named(named):
    out = []
    for name, tag, attrs, line in named:
        out.append('        Named { name: %s, tag: %s, line: %d, attrs: &[%s] },' % (
            rs_str(name), rs_str(tag), line, ', '.join('(%s, %s)' % (rs_str(k), rs_str(v)) for k, v in attrs)))
    return '\n'.join(out)


for rust_name, key, st, setters, named, groups, based, lres in style_out:
    if lres:
        L.append('/// 模板内局部资源（%s 中元素的 <X.Resources> 主题字典别名），按 (元素, 主题字典, 键) 查找' % disp(st.file))
        L.append('pub static LOCALRES_%s: &[LocalRes] = &[' % rust_name)
        for owner, theme, k, v, ln in lres:
            L.append('    LocalRes { owner: %s, theme: %s, key: %s, value: %s, line: %d },' % (rs_str(owner), rs_str(theme), rs_str(k), rs_str(v), ln))
        L.append('];')
    L.append('/// Style `%s` — %s:%d' % (key, disp(st.file), st.line))
    L.append('pub static STYLE_%s: StyleDef = StyleDef {' % rust_name)
    L.append('    key: %s, file: %s, line: %d, based_on: %s,' % (rs_str(key), rs_str(disp(st.file)), st.line,
             'Some(%s)' % rs_str(based) if based else 'None'))
    L.append('    setters: &[%s],' % ', '.join('Setter { prop: %s, value: %s, line: %d }' % (rs_str(p), rs_str(v or ''), ln)
                                             for p, v, ln in setters))
    L.append('    named: &[\n%s\n    ],' % rs_named(named))
    L.append('    groups: &[')
    for gname, states in groups:
        L.append('        Group { name: %s, states: &[' % rs_str(gname))
        for sname, sline, anims, vsetters in states:
            L.append('            State { name: %s, line: %d, setters: &[%s], anims: &[' % (
                rs_str(sname), sline, ', '.join('(%s, %s)' % (rs_str(t), rs_str(v)) for t, v in vsetters)))
            for atag, tgt, prop, frames, aline in anims:
                fr = ', '.join('Frame { kind: %s, key_time: %s, value: %s, key_spline: %s }' % tuple(rs_str(x) for x in f) for f in frames)
                L.append('                Anim { kind: %s, target: %s, prop: %s, line: %d, frames: &[%s] },' % (
                    rs_str(atag), rs_str(tgt), rs_str(prop), aline, fr))
            L.append('            ] },')
        L.append('        ] },')
    L.append('    ],')
    L.append('};')

open(OUT_RS, 'w').write('\n'.join(L) + '\n')
md += ['', '## 重复定义（控件字典内同名 Key）', ''] + ['- %s (%s): %s' % (k, t, ', '.join(s)) for k, t, s in DUPES[:200]]
open(OUT_MD, 'w').write('\n'.join(md) + '\n')
print('keys:', len(root_keys), 'stats:', stats, 'dupes:', len(DUPES), 'styles:', len(style_out))
