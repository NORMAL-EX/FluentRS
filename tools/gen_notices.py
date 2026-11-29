#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""gen_notices.py —— 生成 THIRD_PARTY_NOTICES.md：上游设计数据来源（microsoft-ui-xaml 等）+ 随包资源 + 静态链接的 Rust crate 许可证全文。
用法：python3 tools/gen_notices.py [cargo registry src 目录]   （默认 ~/.cargo/registry/src/*/）"""
import os, re, sys, glob
ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), '..'))
reg = sys.argv[1] if len(sys.argv) > 1 else glob.glob(os.path.expanduser('~/.cargo/registry/src/*/'))[0]
rd = lambda p: open(os.path.join(ROOT, p), encoding='utf-8', errors='replace').read().strip()
out = ['# Third-party notices', '',
       'FluentRS 本身以 MIT 许可证发布（见 LICENSE）。以下第三方材料被用作设计数据来源、随包分发或静态链接进可执行文件，其许可证如下。', '',
       '## 设计数据来源与随包资源', '',
       '| 组件 | 用途 | 许可证 | 全文 |', '|---|---|---|---|',
       '| microsoft-ui-xaml @ 1ca29b7d | 样式、动画数值与 AnimatedVisual 几何（tools/ 生成到 crates/fluent/src/gen/） | MIT | upstream/licenses/LICENSE-microsoft-ui-xaml.txt |',
       '| Windows Community Toolkit @ 656fd357 | SettingsCard / SettingsExpander 样式（副本 upstream/ctk/） | MIT | upstream/ctk/License-CommunityToolkit.md |',
       '| WinUI-Gallery @ 6da9e3ab | 演示用示例文案 | MIT | upstream/licenses/LICENSE-WinUI-Gallery.txt |',
       '| Fluent UI System Icons @ a3de6324 | 无 Segoe Fluent Icons 时的图标矢量（gen/icons.rs） | MIT | assets/icons/LICENSE-FluentSystemIcons.txt |',
       '| Selawik | 无 Segoe UI 时的回退字体（assets/fonts，随包分发） | SIL OFL 1.1 | assets/fonts/LICENSE-Selawik.txt |', '',
       'Segoe UI / Segoe UI Variable / Segoe Fluent Icons / Microsoft YaHei 均在运行时从系统字体目录读取，不随包分发。', '',
       '## 静态链接的 Rust crate', '']
lock = open(os.path.join(ROOT, 'Cargo.lock')).read()
for n, v in re.findall(r'name = "([^"]+)"\nversion = "([^"]+)"\nsource', lock):
    d = os.path.join(reg, f'{n}-{v}')
    lic = re.search(r'^license\s*=\s*"([^"]+)"', open(os.path.join(d, 'Cargo.toml')).read(), re.M).group(1)
    files = sorted(f for f in os.listdir(d) if f.upper().startswith(('LICENSE', 'COPYING')))
    pick = [f for f in files if 'MIT' in f.upper()] or [f for f in files if 'APACHE' not in f.upper()] or files
    out += [f'### {n} {v} — {lic}', '']
    for f in pick[:1]:
        out += ['```', open(os.path.join(d, f), encoding='utf-8', errors='replace').read().strip(), '```', '']
open(os.path.join(ROOT, 'THIRD_PARTY_NOTICES.md'), 'w').write('\n'.join(out) + '\n')
print('THIRD_PARTY_NOTICES.md written')
