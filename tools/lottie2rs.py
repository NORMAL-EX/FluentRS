#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""lottie2rs.py —— 把 microsoft-ui-xaml 中 LottieGen 生成的 AnimatedVisualSource C++（MIT）逐项转换为 Rust 数据。
不做任何"近似"：几何（D2D 路径）、关键帧、缓动、可见性、变换矩阵、描边参数全部原样搬运。
v7：每个被转换函数的函数体逐条语句识别，遇到不认识的语句直接报错退出（v6.1 及以前会静默跳过 `shapes.Append(...)`，
导致汉堡/返回图标转换结果为空）。新增：CompositionContainerShape（嵌套形状 + CenterPoint/Scale/Offset 及其进度绑定动画）、
三参数 CreateSpriteShape 辅助函数（TransformMatrix + FillBrush）、Scale.X/Scale.Y 分量动画、
LottieGen 空间贝塞尔表达式关键帧（Pow(1-_.tN,3)*Vector2(..)+... 形式，tN 为根属性集上的进度绑定标量动画）。
用法：python3 lottie2rs.py <AnimatedXxxVisualSource.cpp> <RUST_NAME> <commit> <out.rs>
"""
import sys, re

SRC, NAME, COMMIT, OUT = sys.argv[1:5]
text = open(SRC, encoding='utf-8-sig').read().replace('\r', '')
lines = text.split('\n')
FN_HDR = re.compile(r'^\s{4,8}(?:winrt::com_ptr<CanvasGeometry>|[A-Z][A-Za-z0-9]*)\s+([A-Za-z][A-Za-z0-9_]*)\(\)\s*$')
FLOAT = r'-?(?:[0-9]+\.?[0-9]*|\.[0-9]+)(?:[eE]-?[0-9]+)?F?'
REF = r'(?:[A-Za-z_][A-Za-z_0-9]*(?:\(\))?)'
ERR = []


def num(s):
    return float(s.rstrip('F'))


# ---- 按函数切分 ----
funcs = {}
i = 0
while i < len(lines):
    m = FN_HDR.match(lines[i])
    if m and i + 1 < len(lines) and lines[i + 1].strip() == '{':
        name, start = m.group(1), i
        depth, j = 0, i + 1
        body = []
        while j < len(lines):
            depth += lines[j].count('{') - lines[j].count('}')
            body.append(lines[j])
            if depth == 0:
                break
            j += 1
        funcs[name] = ('\n'.join(body), start + 1)
        i = j + 1
    else:
        i += 1


def canon(ref):
    """成员缓存名 _xxx / 调用 Xxx() -> 函数名 Xxx"""
    ref = ref.strip()
    if ref.endswith('()'):
        return ref[:-2]
    if ref.startswith('_'):
        cand = ref[1].upper() + ref[2:]
        for f in funcs:
            if f.lower() == cand.lower():
                return f
        return cand
    return ref


def stmts(name):
    """函数体中的语句（去掉注释、花括号、空行）"""
    body, _ = funcs[name]
    for l in body.split('\n'):
        l = l.strip()
        if not l or l in ('{', '}') or l.startswith('//'):
            continue
        yield l


def vec(s):
    s = s.strip()
    if s in ('true', 'false'):
        return [1.0 if s == 'true' else 0.0]
    return [num(x) for x in re.findall(FLOAT, s)]


ROOT_PROGRESS = r'(?:_rootProgress|RootProgress\(\))'
BOUND = re.compile(r'^StartProgressBoundAnimation\((\w+), L"([\w.]+)", (%s), %s\);$' % (REF, ROOT_PROGRESS))

# ---- 缓动 ----
easings, easing_idx = [], {}


def easing(ref):
    name = canon(ref)
    if name in easing_idx:
        return easing_idx[name]
    body, ln = funcs.get(name, ('', 0))
    m = re.search(r'CreateCubicBezierEasingFunction\(\{\s*(%s),\s*(%s)\s*\},\s*\{\s*(%s),\s*(%s)\s*\}\)' % ((FLOAT,) * 4), body)
    if m:
        e = 'Easing::Bezier([%s])' % ', '.join(repr(num(x)) for x in m.groups())
    elif 'CreateStepEasingFunction' in body:
        if 'IsFinalStepSingleFrame(true)' in body:
            e = 'Easing::HoldThenStep'
        elif 'IsInitialStepSingleFrame(true)' in body:
            e = 'Easing::StepThenHold'
        else:
            e = 'Easing::Step'
    elif 'CreateLinearEasingFunction' in body:
        e = 'Easing::Linear'
    else:
        ERR.append('unknown easing ' + ref); e = 'Easing::Linear'
    easing_idx[name] = len(easings)
    easings.append((e, name, ln))
    return easing_idx[name]


# ---- 根属性集变量（表达式中的 _.tN）与表达式关键帧 ----
root_vars = {}          # 'tN' -> anim index
exprs = []              # (var_name, [8 floats], src_line)
BEZ_EXPR = re.compile(
    r'^Pow\(1-_\.(\w+),3\)\*Vector2\((%s),(%s)\)\+\(3\*Square\(1-_\.\1\)\*_\.\1\*Vector2\((%s),(%s)\)\)'
    r'\+\(3\*\(1-_\.\1\)\*Square\(_\.\1\)\*Vector2\((%s),(%s)\)\)\+\(Pow\(_\.\1,3\)\*Vector2\((%s),(%s)\)\)$' % ((FLOAT,) * 8))

# ---- 关键帧动画 ----
anims, anim_idx = [], {}
VAL = r'(\{[^}]*\}|%s|true|false)' % FLOAT
EASE = r'(?:,\s*(%s))?' % REF


def anim(ref):
    name = canon(ref)
    if name in anim_idx:
        return anim_idx[name]
    if name not in funcs:
        ERR.append('anim not found ' + ref); return 0
    _, ln = funcs[name]
    kind, keys = None, []
    for l in stmts(name):
        m = re.match(r'^const auto result = (?:_\w+ = )?(?:_c\.)?Create(Scalar|Boolean|Vector2|Vector3|Color)KeyFrameAnimation\((%s),\s*%s%s\);$' % (FLOAT, VAL, EASE), l)
        if m:
            kind = m.group(1); keys.append((num(m.group(2)), vec(m.group(3)), easing(m.group(4)) if m.group(4) else None, None)); continue
        m = re.match(r'^result\.InsertKeyFrame\((%s),\s*%s%s\);$' % (FLOAT, VAL, EASE), l)
        if m:
            keys.append((num(m.group(1)), vec(m.group(2)), easing(m.group(3)) if m.group(3) else None, None)); continue
        m = re.match(r'^result\.InsertExpressionKeyFrame\((%s),\s*L"([^"]*)"%s\);$' % (FLOAT, EASE), l)
        if m:
            bm = BEZ_EXPR.match(m.group(2))
            if not bm:
                ERR.append('unsupported expression in %s: %s' % (name, m.group(2))); continue
            exprs.append((bm.group(1), [num(x) for x in bm.groups()[1:]], ln))
            keys.append((num(m.group(1)), [0.0, 0.0], easing(m.group(3)) if m.group(3) else None, len(exprs) - 1)); continue
        if l == 'result.SetReferenceParameter(L"_", _root);' or l == 'return result;':
            continue
        ERR.append('anim stmt %s: %s' % (name, l))
    if kind is None:
        ERR.append('anim kind ' + name); kind = 'Scalar'
    if not keys:
        ERR.append('no keys ' + name)
    anim_idx[name] = len(anims)
    anims.append((kind, keys, name, ln))
    return anim_idx[name]


# ---- 几何 ----
paths, path_idx = [], {}


def geometry(fname):
    if fname in path_idx:
        return path_idx[fname]
    body, ln = funcs[fname]
    if 'CreateGeometryGroup' in body:
        # D2D GeometryGroup：子几何按顺序合并为一条路径；运行时统一按 Winding 填充，故只接受 D2D1_FILL_MODE_WINDING
        if 'D2D1_FILL_MODE_WINDING' not in body:
            ERR.append('geometry group fill mode not WINDING: ' + fname)
        figs = []
        for child in re.findall(r'(Geometry_\d+)\(\)\.get\(\)->Geometry\(\)', body):
            figs += paths[geometry(child)][0]
        if not figs:
            ERR.append('empty geometry group ' + fname)
        path_idx[fname] = len(paths)
        paths.append((figs, fname, ln))
        return path_idx[fname]
    figs, cur = [], None
    for l in body.split('\n'):
        l = l.strip()
        if l.startswith('sink->BeginFigure'):
            p = vec(l.split('(', 1)[1].split('}')[0])
            cur = {'start': p, 'segs': [], 'closed': False}
        elif l.startswith('sink->AddLine'):
            cur['segs'].append(('Line', vec(l.split('(', 1)[1])))
        elif l.startswith('sink->AddBezier'):
            v = vec(l.split('(', 1)[1])
            if len(v) != 6: ERR.append('bezier ' + l)
            cur['segs'].append(('Cubic', v))
        elif l.startswith('sink->EndFigure'):
            cur['closed'] = 'CLOSED' in l
            figs.append(cur); cur = None
        elif l.startswith('sink->SetFillMode'):
            pass
        elif l.startswith('sink->'):
            ERR.append('unsupported sink op ' + l)
    if not figs:
        ERR.append('geometry without figures ' + fname)
    path_idx[fname] = len(paths)
    paths.append((figs, fname, ln))
    return path_idx[fname]


def path_of_expr(expr):
    """CompositionPath(...Geometry_N()) / Path() / _path"""
    g = re.search(r'(Geometry(?:_\d+)?)\(\)', expr)
    if g:
        return geometry(g.group(1))
    name = canon(expr)
    body, _ = funcs[name]
    g = re.search(r'(Geometry(?:_\d+)?)\(\)', body)
    if not g: ERR.append('path expr ' + expr)
    return geometry(g.group(1))


pathgeoms, pg_idx = [], {}


KAPPA = 0.5522847498


def ellipse_path(name, body, ln):
    """CompositionEllipseGeometry：Center（默认 0,0）+ Radius；起点取 12 点钟方向、顺时针（与 Lottie 椭圆一致；
    Composition 椭圆的实际起点未在源码中核实，只影响旋转加载圈的相位）"""
    r = re.search(r'result\.Radius\(\{([^}]*)\}\);', body)
    c = re.search(r'result\.Center\(\{([^}]*)\}\);', body)
    if not r: ERR.append('ellipse without Radius ' + name); return 0
    rx, ry = vec(r.group(1)); cx, cy = vec(c.group(1)) if c else (0.0, 0.0)
    k = KAPPA
    segs = [('Cubic', [cx + k * rx, cy - ry, cx + rx, cy - k * ry, cx + rx, cy]),
            ('Cubic', [cx + rx, cy + k * ry, cx + k * rx, cy + ry, cx, cy + ry]),
            ('Cubic', [cx - k * rx, cy + ry, cx - rx, cy + k * ry, cx - rx, cy]),
            ('Cubic', [cx - rx, cy - k * ry, cx - k * rx, cy - ry, cx, cy - ry])]
    paths.append(([{'start': [cx, cy - ry], 'segs': segs, 'closed': True}], name, ln))
    return len(paths) - 1


def pathgeom(ref):
    name = canon(ref)
    if name in pg_idx:
        return pg_idx[name]
    body, ln = funcs[name]
    if 'CreateEllipseGeometry' in body:
        p = ellipse_path(name, body, ln)
        for l in stmts(name):
            if not (re.match(r'^const auto result = (?:_\w+ = )?_c\.CreateEllipseGeometry\(\);$', l) or l == 'return result;'
                    or re.match(r'^result\.(Radius|Center)\(', l) or re.match(r'^result\.(TrimStart|TrimEnd|TrimOffset)\(', l) or l.startswith('StartProgressBoundAnimation(result, L"Trim')):
                ERR.append('ellipse stmt %s: %s' % (name, l))
    else:
        m = re.search(r'CreatePathGeometry\((.*)\);', body)
        if not m: ERR.append('unsupported geometry ' + name); return 0
        p = path_of_expr(m.group(1))
    props = {'TrimStart': ('S', 0.0), 'TrimEnd': ('S', 1.0), 'TrimOffset': ('S', 0.0)}
    for pm in re.finditer(r'result\.(TrimStart|TrimEnd|TrimOffset)\((%s)\)' % FLOAT, body):
        props[pm.group(1)] = ('S', num(pm.group(2)))
    for am in re.finditer(r'StartProgressBoundAnimation\(result, L"(\w+)", ([A-Za-z_0-9()]+), [A-Za-z_0-9()]+\)', body):
        if am.group(1) not in props: ERR.append('pathgeom anim prop ' + am.group(1))
        props[am.group(1)] = ('A', anim(am.group(2)))
    pg_idx[name] = len(pathgeoms)
    pathgeoms.append((p, props, name, ln))
    return pg_idx[name]


# ---- 形状：CompositionShape 的 CenterPoint/Scale/RotationAngleInDegrees/Offset/TransformMatrix ----
def shape_xf_stmt(l, st, name):
    """形状变换语句（精灵与容器共用）；识别则返回 True"""
    m = re.match(r'^result\.(CenterPoint|Scale|Offset)\(\{([^}]*)\}\);$', l)
    if m:
        st[{'CenterPoint': 'center', 'Scale': 'scale', 'Offset': 'offset'}[m.group(1)]] = vec(m.group(2)); return True
    m = re.match(r'^result\.RotationAngleInDegrees\((%s)\);$' % FLOAT, l)
    if m:
        st['rot'] = ('S', num(m.group(1))); return True
    m = re.match(r'^result\.TransformMatrix\(\{([^}]*)\}\);$', l)
    if m:
        st['matrix'] = vec(m.group(1)); return True
    m = BOUND.match(l)
    if m and m.group(1) == 'result':
        prop, a = m.group(2), anim(m.group(3))
        if prop == 'RotationAngleInDegrees': st['rot'] = ('A', a)
        elif prop == 'Offset': st['offset_anim'] = a
        elif prop == 'Scale.X': st['scale_anim_x'] = a
        elif prop == 'Scale.Y': st['scale_anim_y'] = a
        elif prop == 'Scale': st['scale_vec'] = a
        else: ERR.append('shape anim prop %s %s' % (prop, name))
        return True
    return False


def check_xf_order(st, name):
    # TransformMatrix 在 CenterPoint/Scale/Rotation 之后应用：ProgressRingIndeterminate.cpp 的 ContainerShape 同时设置
    # TransformMatrix{5,0,0,5,40,40} 与绕原点的 RotationAngleInDegrees 动画，只有"先旋转缩放、后 TransformMatrix"才是绕圆心旋转。
    # Offset 与 TransformMatrix 同时出现的次序仍无依据，遇到就停（宁可失败也不猜）。
    if 'matrix' in st and any(k in st for k in ('offset', 'offset_anim')):
        ERR.append('shape %s uses both TransformMatrix and Offset' % name)


def brush_ref(ref):
    """主题画刷：('fg'|'bg', 不透明度 P)。前景画刷可带属性集 Opacity0（ColorRGB(_theme.Foreground.W*my.Opacity0, ...)）及其进度绑定动画"""
    name = canon(ref)
    body = funcs.get(name, ('', 0))[0]
    if not body:
        return ('fg', ('S', 1.0))
    kind = 'bg' if '_theme.Background' in body else 'fg'
    op = ('S', 1.0)
    m = re.search(r'propertySet\.InsertScalar\(L"Opacity0", (%s)\);' % FLOAT, body)
    if m: op = ('S', num(m.group(1)))
    for l in body.split('\n'):
        mm = BOUND.match(l.strip())
        if mm and mm.group(1) == 'propertySet' and mm.group(2) == 'Opacity0': op = ('A', anim(mm.group(3)))
    if 'my.Opacity0' in body and not m: ERR.append('brush opacity property missing ' + name)
    return (kind, op)


sprites, sp_seen = [], set()
conts = []


def shape(ref, parent):
    """返回该形状子树内的叶子精灵下标列表（按 Append 次序，深度优先）"""
    name = canon(ref)
    if name in sp_seen:
        ERR.append('shape referenced twice ' + name); return []
    sp_seen.add(name)
    body, _ = funcs[name]
    return container(name, parent) if 'CreateContainerShape' in body else [sprite(name, parent)]


def container(name, parent):
    _, ln = funcs[name]
    ci = len(conts); conts.append(None)
    st, leaves = {}, []
    for l in stmts(name):
        if re.match(r'^const auto result = (?:_\w+ = )?_c\.CreateContainerShape\(\);$', l) or l in ('const auto shapes = result.Shapes();', 'return result;'):
            continue
        m = re.match(r'^(?:shapes|result\.Shapes\(\))\.Append\((%s)\);$' % REF, l)
        if m:
            leaves += shape(m.group(1), ci); continue
        if shape_xf_stmt(l, st, name):
            continue
        ERR.append('container stmt %s: %s' % (name, l))
    check_xf_order(st, name)
    conts[ci] = (st, parent, name, ln)
    return leaves


def sprite_helper_arity():
    m = re.search(r'CompositionSpriteShape CreateSpriteShape\(CompositionGeometry geometry, (?:winrt::)?float3x2 transformMatrix(, CompositionBrush fillBrush)?\)', text)
    return 0 if not m else (3 if m.group(1) else 2)


HELPER_ARITY = sprite_helper_arity()


def sprite(name, parent):
    _, ln = funcs[name]
    st = {'thickness': 1.0, 'start_cap': 'Flat', 'end_cap': 'Flat', 'dash_cap': 'Flat', 'join': 'Miter', 'miter': 1.0,
          'stroke': False, 'fill': False}
    geom_local, geom = None, None
    for l in stmts(name):
        m = re.match(r'^const auto geometry = (%s);$' % REF, l)
        if m:
            geom_local = m.group(1); continue
        m = re.match(r'^const auto result = (?:_\w+ = )?_c\.CreateSpriteShape\((%s)\);$' % REF, l)
        if m:
            g = m.group(1); geom = pathgeom(geom_local if g == 'geometry' else g); continue
        m = re.match(r'^const auto result = (?:_\w+ = )?CreateSpriteShape\((%s),\s*\{([^}]*)\}(?:,\s*(%s))?\);$' % (REF, REF), l)
        if m:
            g = m.group(1); geom = pathgeom(geom_local if g == 'geometry' else g)
            st['matrix'] = vec(m.group(2))
            nargs = 3 if m.group(3) else 2
            if nargs != HELPER_ARITY: ERR.append('CreateSpriteShape helper arity mismatch in ' + name)
            if m.group(3):
                st['fill'] = True; st['fill_ref'] = m.group(3); st['paint'] = brush_ref(m.group(3))
            continue
        if l == 'return result;':
            continue
        m = re.match(r'^result\.(\w+)\(([^;]*)\);$', l)
        if m and m.group(1) in ('StrokeBrush', 'FillBrush', 'StrokeThickness', 'StrokeStartCap', 'StrokeEndCap', 'StrokeDashCap', 'StrokeLineJoin', 'StrokeMiterLimit'):
            prop, val = m.group(1), m.group(2).strip()
            if prop == 'StrokeBrush': st['stroke'] = True; st['stroke_ref'] = val; st['paint'] = brush_ref(val)
            elif prop == 'FillBrush': st['fill'] = True; st['fill_ref'] = val; st['paint'] = brush_ref(val)
            elif prop == 'StrokeThickness': st['thickness'] = num(val)
            elif prop == 'StrokeStartCap': st['start_cap'] = val.split('::')[-1]
            elif prop == 'StrokeEndCap': st['end_cap'] = val.split('::')[-1]
            elif prop == 'StrokeDashCap': st['dash_cap'] = val.split('::')[-1]
            elif prop == 'StrokeLineJoin': st['join'] = val.split('::')[-1]
            elif prop == 'StrokeMiterLimit': st['miter'] = num(val)
            continue
        if shape_xf_stmt(l, st, name):
            continue
        ERR.append('sprite stmt %s: %s' % (name, l))
    if geom is None:
        ERR.append('sprite without geometry ' + name); geom = 0
    for ref_key in ('stroke_ref', 'fill_ref'):
        if ref_key in st and 'Foreground' not in st[ref_key] and 'Background' not in st[ref_key]:
            ERR.append('brush not bound to theme Foreground/Background: %s %s' % (name, st[ref_key]))
    check_xf_order(st, name)
    sprites.append((geom, st, parent, name, ln))
    return len(sprites) - 1


# ---- 视觉树 ----
visuals, v_idx = [], {}


def visual(ref):
    name = canon(ref)
    if name in v_idx:
        return v_idx[name]
    body, ln = funcs[name]
    v = {'kind': 'Shape' if 'CreateShapeVisual' in body else 'Container', 'size': None, 'clip': False,
         'matrix': None, 'visible': True, 'visible_anim': None, 'opacity_anim': None, 'children': [], 'shapes': [], 'opacity': 1.0}
    v_idx[name] = len(visuals); visuals.append(None)
    for l in stmts(name):
        if re.match(r'^const auto result = (?:_\w+ = )?_c\.Create(?:Container|Shape)Visual\(\);$', l) or l in (
                'return result;', 'const auto shapes = result.Shapes();', 'const auto children = result.Children();'):
            continue
        if l.startswith('result.Size('): v['size'] = vec(l); continue
        if l.startswith('result.Clip('): v['clip'] = True; continue
        if l.startswith('result.TransformMatrix('): v['matrix'] = vec(l); continue
        if l.startswith('result.IsVisible('): v['visible'] = 'true' in l; continue
        if l.startswith('result.Opacity('): v['opacity'] = vec(l)[0]; continue
        m = re.match(r'^(?:children|result\.Children\(\))\.InsertAtTop\((%s)\);$' % REF, l)
        if m:
            v['children'].append(visual(m.group(1))); continue
        m = re.match(r'^(?:shapes|result\.Shapes\(\))\.Append\((%s)\);$' % REF, l)
        if m:
            v['shapes'] += shape(m.group(1), None); continue
        m = BOUND.match(l)
        if m and m.group(1) == 'result':
            if m.group(2) == 'IsVisible': v['visible_anim'] = anim(m.group(3))
            elif m.group(2) == 'Opacity': v['opacity_anim'] = anim(m.group(3))
            else: ERR.append('visual anim %s %s' % (m.group(2), name))
            continue
        ERR.append('visual stmt %s: %s' % (name, l))
    visuals[v_idx[name]] = (v, name, ln)
    return v_idx[name]


# ---- 根：Root() ----
root_children = []
for l in stmts('Root'):
    if re.match(r'^const auto result = _root = _c\.CreateContainerVisual\(\);$', l) or l in (
            'return result;', 'const auto children = result.Children();', 'const auto propertySet = result.Properties();'):
        continue
    if re.match(r'^propertySet\.InsertScalar\(L"\w+", 0\.0F\);$', l):
        continue
    m = re.match(r'^(?:children|result\.Children\(\))\.InsertAtTop\((%s)\);$' % REF, l)
    if m:
        root_children.append(visual(m.group(1))); continue
    m = BOUND.match(l)
    if m and m.group(1) == 'propertySet':
        root_vars[m.group(2)] = anim(m.group(3)); continue
    ERR.append('Root stmt: ' + l)
for var, _, _ in exprs:
    if var not in root_vars: ERR.append('expression variable not bound on root property set: ' + var)

dur = int(re.search(r'c_durationTicks\{\s*(\d+)L?\s*\}', text).group(1))
size = vec(re.search(r'(?:winrt::)?float2 Size\(\) const\s*\{\s*return \{([^}]*)\}', text).group(1))
markers = re.findall(r'\{\s*L"(\w+)",\s*(%s)\s*\}' % FLOAT, text)
hdr = '\n'.join(l for l in lines[:20] if 'LottieGen' in l or 'Input file' in l or '.json' in l)

if ERR:
    print('ERRORS:'); [print('  ', e) for e in ERR]; sys.exit(1)


def f(x): return repr(float(x)) if '.' in repr(float(x)) or 'e' in repr(float(x)) else repr(float(x)) + '.0'
def arr(v): return '[' + ', '.join(f(x) for x in v) + ']'
def mat2d4(m):  # 4x4 行主序 → 2D 仿射 [m11,m12,m21,m22,dx,dy]
    if m is None: return '[1.0, 0.0, 0.0, 1.0, 0.0, 0.0]'
    if len(m) == 16: return arr([m[0], m[1], m[4], m[5], m[12], m[13]])
    return arr(m)
def prop(p): return 'P::S(%s)' % f(p[1]) if p[0] == 'S' else 'P::A(%d)' % p[1]
def opt(x): return 'None' if x is None else 'Some(%d)' % x
def xf_of(st):
    if not any(k in st for k in ('scale', 'offset', 'center', 'rot', 'offset_anim', 'scale_anim_x', 'scale_anim_y', 'scale_vec')):
        return 'None'
    return 'Some(SpriteXf { scale: %s, scale_anim: [%s, %s], scale_vec: %s, rot: %s, offset: %s, offset_anim: %s, center: %s })' % (
        arr(st.get('scale', [1.0, 1.0])), opt(st.get('scale_anim_x')), opt(st.get('scale_anim_y')), opt(st.get('scale_vec')), prop(st.get('rot', ('S', 0.0))),
        arr(st.get('offset', [0.0, 0.0])), opt(st.get('offset_anim')), arr(st.get('center', [0.0, 0.0])))


o = ['// 自动生成（tools/lottie2rs.py）—— 请勿手改。',
     '// 来源：microsoft-ui-xaml @ %s : %s（MIT 许可，LottieGen 生成的 AnimatedVisual）' % (COMMIT, SRC.split('muxc/')[-1]),
     '// %s' % hdr.replace('\n', ' | '),
     '#![allow(clippy::all)]', 'use crate::lottie::*;',
     'pub static %s: AnimatedVisual = AnimatedVisual {' % NAME,
     '    size: %s, duration_ticks: %d, root: &[%s],' % (arr(size), dur, ', '.join(map(str, root_children))),
     '    markers: &[%s],' % ', '.join('("%s", %s)' % (k, f(num(v))) for k, v in markers),
     '    easings: &['] + ['        %s, // %s @L%d' % (e, n, ln) for e, n, ln in easings] + ['    ],', '    anims: &[']
for k, keys, n, ln in anims:
    ks = ', '.join('K { p: %s, v: %s, e: %s, x: %s }' % (f(p), arr(v + [0.0] * (3 - len(v))), opt(e), opt(x)) for p, v, e, x in keys)
    o.append('        Anim { kind: AK::%s, keys: &[%s] }, // %s @L%d' % (k, ks, n, ln))
o += ['    ],', '    exprs: &[']
for var, pts, ln in exprs:
    o.append('        Expr { var: %d, pts: %s }, // 三次贝塞尔(_.%s) @L%d' % (root_vars[var], arr(pts), var, ln))
o += ['    ],', '    paths: &[']
for figs, n, ln in paths:
    fs = []
    for fg in figs:
        segs = ', '.join(('Seg::Line(%s)' % arr(v)) if t == 'Line' else ('Seg::Cubic(%s)' % arr(v)) for t, v in fg['segs'])
        fs.append('Fig { start: %s, closed: %s, segs: &[%s] }' % (arr(fg['start']), 'true' if fg['closed'] else 'false', segs))
    o.append('        &[%s], // %s @L%d' % (', '.join(fs), n, ln))
o += ['    ],', '    geoms: &[']
for p, props, n, ln in pathgeoms:
    o.append('        Geom { path: %d, trim_start: %s, trim_end: %s, trim_offset: %s }, // %s @L%d' % (
        p, prop(props['TrimStart']), prop(props['TrimEnd']), prop(props['TrimOffset']), n, ln))
o += ['    ],', '    conts: &[']
for st, parent, n, ln in conts:
    o.append('        Cont { matrix: %s, xf: %s, parent: %s }, // %s @L%d' % (mat2d4(st.get('matrix')), xf_of(st), opt(parent), n, ln))
o += ['    ],', '    sprites: &[']
for g, st, parent, n, ln in sprites:
    pk, pop = st.get('paint', ('fg', ('S', 1.0)))
    o.append('        Sprite { geom: %d, matrix: %s, stroke: %s, fill: %s, thickness: %s, start_cap: Cap::%s, end_cap: Cap::%s, join: Join::%s, miter: %s, xf: %s, parent: %s, bg: %s, opacity: %s }, // %s @L%d' % (
        g, mat2d4(st.get('matrix')), 'true' if st['stroke'] else 'false', 'true' if st['fill'] else 'false', f(st['thickness']),
        st['start_cap'], st['end_cap'], st['join'], f(st['miter']), xf_of(st), opt(parent), 'true' if pk == 'bg' else 'false', prop(pop), n, ln))
o += ['    ],', '    visuals: &[']
for v, n, ln in visuals:
    o.append('        Vis { shape: %s, size: %s, clip: %s, matrix: %s, visible: %s, visible_anim: %s, opacity: %s, opacity_anim: %s, children: &[%s], sprites: &[%s] }, // %s @L%d' % (
        'true' if v['kind'] == 'Shape' else 'false', arr(v['size'] or [0, 0]), 'true' if v['clip'] else 'false', mat2d4(v['matrix']),
        'true' if v['visible'] else 'false', opt(v['visible_anim']), f(v['opacity']), opt(v.get('opacity_anim')),
        ', '.join(map(str, v['children'])), ', '.join(map(str, v['shapes'])), n, ln))
o += ['    ],', '};']
open(OUT, 'w').write('\n'.join(o) + '\n')
print('ok: visuals=%d conts=%d sprites=%d geoms=%d paths=%d anims=%d exprs=%d easings=%d markers=%d dur=%d size=%s' % (
    len(visuals), len(conts), len(sprites), len(pathgeoms), len(paths), len(anims), len(exprs), len(easings), len(markers), dur, size))
for e, n, ln in easings: print('  easing', n, e)
