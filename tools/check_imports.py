#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""check_imports.py —— 验收：exe 静态导入表只允许 kernel32.dll；每个导入函数以及 sys.rs 中运行期加载的必需函数，
按 Win32 元数据（Windows.Win32.winmd 的 SupportedOSPlatform）检查最低系统版本，标出高于 Windows 7（windows6.1）的项。
用法：python3 check_imports.py <exe> <win32_minos.json> <sys.rs>"""
import sys, re, json, subprocess, os, glob
exe, mj, sysrs = sys.argv[1:4]
minos = json.load(open(mj))
readobj = glob.glob(os.path.expanduser('~/.rustup/toolchains/nightly-*/lib/rustlib/*/bin/llvm-readobj'))[0]
out = subprocess.run([readobj, '--coff-imports', exe], capture_output=True, text=True).stdout
imports = {}; cur = None
for line in out.splitlines():
    m = re.search(r'Name: (\S+\.dll)', line, re.I)
    if m: cur = m.group(1).lower(); imports.setdefault(cur, []); continue
    m = re.search(r'Symbol: (\S+)', line)
    if m and cur: imports[cur].append(m.group(1))
def ver(v):
    if not v: return (0,)
    return tuple(int(x) for x in re.findall(r'\d+', v))
W7 = (6, 1)
bad = []
print('== 静态导入表 ==')
for dll, fns in imports.items():
    print(f'{dll}: {len(fns)} 个函数')
    for f in fns:
        v = minos.get(dll, {}).get(f)
        if v and ver(v)[:2] > W7: bad.append((dll, f, v))
extra = [d for d in imports if d != 'kernel32.dll']
print('非 kernel32 的静态导入:', extra or '无')
print('== 运行期加载的必需函数（sys.rs req 段）==')
src = open(sysrs, encoding='utf-8').read()
for m in re.finditer(r'api!\((\w+), "([\w.]+)", req \{(.*?)\} opt \{(.*?)\}\);', src, re.S):
    dll = m.group(2).lower()
    for kind, body in (('必需', m.group(3)), ('可选', m.group(4))):
        for f in re.findall(r'(\w+):\s*fn', body):
            v = minos.get(dll, {}).get(f)
            tag = ' ← 高于 Win7' if v and ver(v)[:2] > W7 else ''
            if kind == '必需' and tag: bad.append((dll, f, v))
            print(f'  [{kind}] {dll}!{f}: {v or "未标注(早于元数据起点)"}{tag}')
print('== 结论 ==')
print('高于 Win7 的必需/静态导入:', bad or '无')
