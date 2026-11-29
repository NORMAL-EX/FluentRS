#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""compare.py —— 自动对比：WinUI 3 参考图（tools/refcap 产出）vs 本库离屏渲染（fluent-headless --controls 产出）。
同名文件逐像素比较：尺寸不同即判"布局差异"；否则输出 最大通道差 / 平均差 / 超阈值像素占比 / 平均 ΔE76，并生成差异热图与 HTML 报告。
依赖：Pillow（pip install pillow）。用法：python3 compare.py <ref_dir> <ours_dir> <report_dir> [阈值=8]"""
import sys, os, math, html
from PIL import Image, ImageChops
ref, ours, rep = sys.argv[1:4]
thr = int(sys.argv[4]) if len(sys.argv) > 4 else 8
os.makedirs(os.path.join(rep, 'diff'), exist_ok=True)
def lab(c):
    def f(u):
        u /= 255.0; u = ((u + 0.055) / 1.055) ** 2.4 if u > 0.04045 else u / 12.92; return u
    r, g, b = (f(x) for x in c[:3])
    x, y, z = (0.4124*r + 0.3576*g + 0.1805*b) / 0.95047, 0.2126*r + 0.7152*g + 0.0722*b, (0.0193*r + 0.1192*g + 0.9505*b) / 1.08883
    t = lambda v: v ** (1/3) if v > 0.008856 else 7.787*v + 16/116
    return (116*t(y) - 16, 500*(t(x) - t(y)), 200*(t(y) - t(z)))
rows = []
for name in sorted(os.listdir(ref)):
    if not name.endswith('.png'): continue
    po = os.path.join(ours, name)
    if not os.path.exists(po): rows.append((name, '缺少本库渲染', None)); continue
    a = Image.open(os.path.join(ref, name)).convert('RGB'); b = Image.open(po).convert('RGB')
    if a.size != b.size: rows.append((name, f'尺寸不同（布局差异）ref={a.size} ours={b.size}', None)); continue
    d = ImageChops.difference(a, b); px = list(d.getdata()); n = len(px)
    mx = max(max(p) for p in px); mean = sum(sum(p) for p in px) / (3 * n); over = sum(1 for p in px if max(p) > thr) / n
    pa, pb = list(a.getdata()), list(b.getdata()); de = 0.0; k = 0
    for i in range(0, n, max(1, n // 20000)):
        if pa[i] != pb[i]:
            l1, l2 = lab(pa[i]), lab(pb[i]); de += math.dist(l1, l2)
        k += 1
    heat = d.point(lambda v: min(255, v * 8)); heat.save(os.path.join(rep, 'diff', name))
    rows.append((name, None, (mx, mean, over, de / max(k, 1))))
with open(os.path.join(rep, 'report.html'), 'w', encoding='utf-8') as fh:
    fh.write('<meta charset="utf-8"><title>对比报告</title><style>td,th{border:1px solid #ccc;padding:4px;font:12px sans-serif}img{image-rendering:pixelated}</style>')
    fh.write(f'<h2>WinUI 3 参考 vs Fluent RS（阈值 {thr}）</h2><table><tr><th>名称</th><th>最大差</th><th>平均差</th><th>超阈值像素</th><th>平均ΔE76</th><th>参考</th><th>本库</th><th>差异×8</th></tr>')
    for name, err, m in rows:
        if err: fh.write(f'<tr><td>{html.escape(name)}</td><td colspan=7>{html.escape(err)}</td></tr>'); continue
        fh.write(f'<tr><td>{name}</td><td>{m[0]}</td><td>{m[1]:.3f}</td><td>{m[2]*100:.2f}%</td><td>{m[3]:.3f}</td>'
                 f'<td><img src="{os.path.relpath(os.path.join(ref, name), rep)}"></td><td><img src="{os.path.relpath(os.path.join(ours, name), rep)}"></td><td><img src="diff/{name}"></td></tr>')
    fh.write('</table>')
ok = sum(1 for r in rows if r[2] and r[2][0] == 0)
print(f'compared {len(rows)}; identical {ok}; layout-mismatch {sum(1 for r in rows if r[1] and "尺寸" in r[1])}; report: {os.path.join(rep, "report.html")}')
