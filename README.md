# Fluent RS —— WinUI 3 (Fluent 2) 视觉与动画复刻（Rust）· 垂直切片：Button / CheckBox / TextBox

## 唯一依据
- 样式/动画：microsoft-ui-xaml @ `1ca29b7d1c7ccc527ede3d458315ee70afb5f294`（2026-11-28，MIT）。
  - `tools/extract_tokens.py` 解析 XAML → `crates/fluent/src/gen/tokens.rs`（444 个资源 × 浅/深色、10 个样式、全部视觉状态，每个值带"文件:行"解析链；
    完整出处表见 `reports/tokens_provenance.md`）。
  - `tools/extract_tokens.py` 另生成模板内局部资源表 `LOCALRES_*`（如 InfoBar 关闭按钮的 Button.Resources）。
  - `tools/lottie2rs.py` 把 `AnimatedAcceptVisualSource.cpp`（CheckBox 勾选绘制动画，LottieGen 生成）逐项转为 `gen/anim_accept.rs`。
  - 框架行为按源码逐行移植并在代码注释标出处：圆角边框几何（geometry.cpp:895）、布局取整（uielement.cpp:4886、TextBlock.cpp:1730、Border.cpp:392）、
    焦点框（FocusRectManager.cpp）、BrushTransition（SharedTransitionAnimations.cpp / WUCBrushManager.cpp）、AnimatedIcon 状态机（AnimatedIcon.cpp）、
    三态切换（ToggleButton_Partial.cpp）、CheckBox 状态名（CheckBox_Partial.cpp）、TextBox 删除按钮条件（TextBox.cpp）。

## 图标（Segoe Fluent Icons 不可随包分发的替代方案）
三级，按顺序取第一个可用：
1. **AnimatedVisual 图标**（勾选、展开箭头、汉堡、设置、返回）：用 microsoft-ui-xaml 源码中的矢量几何（MIT），任何系统都与原版一致。
2. **系统已装 Segoe Fluent Icons**（Win11 自带）：运行时按 `%WINDIR%\Fonts\SegoeIcons.ttf` 路径读取原字形——不随包分发，与原版一致。
3. **否则**（Win7 / 8.1 / 未装该字体的 Win10 / WinPE）：随包的 **Fluent UI System Icons**（微软官方 Fluent 2 图标库，MIT）SVG 矢量，
   `tools/build_icons.py` 逐条解析（含弧线→贝塞尔）为 `gen/icons.rs`，按渲染字号挑选最接近的设计尺寸（12/16/20/24）。
   不用其字体文件：字体版对每个字形做了高度归一化，会丢失各设计尺寸的真实比例。
   映射表（Segoe 码位 → Fluent 图标）只登记实际用到的字形（tools/build_icons.py 的 MAP）。
- **SymbolIcon 码位**：WinUI 的 SymbolIcon 先经 CSymbolIcon::ConvertSymbolValueToGlyph 把旧码位换成新码位再取字形（icon.cpp:461，如 Cancel 0xE10A → 0xE711）；
  `tools/build_icons.py` 从该源码自动生成 `symbol_glyph()`，导航栏、右键菜单、InfoBar 关闭按钮都先转换（v10 起）。
- **InfoBar 状态图标**：系统字形是底圆 + 符号两层；回退时用实心圆 + 取自"圆 + 镂空符号"图标的镂空部分，同样两层叠放。

## 渲染与兼容
- 只重绘变化的区域（v11）：控件视觉指纹不变就不画；变了只重绘该控件所在区域，结果与整帧绘制逐位一致（fluent-headless --verify-regions）。空闲零开销。
- 唯一光栅器：tiny-skia（CPU）。GPU 只经 DWM 合成参与，因此"有/无 GPU"像素一致是构造保证。呈现：32bpp DIB + StretchDIBits。
- 系统 DLL：exe 只静态导入 kernel32；user32/gdi32/dwmapi/shcore/imm32/ntdll 全部运行期按 System32 全路径加载，缺失即降级。
- 字体：Segoe UI Variable（Win11）→ Segoe UI（Win7–10）→ 随包 Selawik（OFL，微软开源的 Segoe UI 替代）；CJK：YaHei UI → YaHei → SimSun。全部按文件路径读取，不读注册表。
- DWM：Win11 圆角偏好、深色标题栏（Win10 1809+）、Mica（Win11 22H2+，可开关）；DWM 不可用 → 纯色背景，客户区布局不变。
- DPI：清单声明 PerMonitorV2/PerMonitor/System；WM_DPICHANGED 动态重排；布局取整按 WinUI 规则对齐物理像素。

## 强调色
默认：Windows 11 25H2 默认强调色 Blue **#0078D4**（依据：你提供的 https://gist.github.com/colettesnow/8ae372989f3ddbbf62f07784db8186d4 ）。
该表只给基色；Light1–3/Dark1–3 沿用上游源码 SystemThemingInterop.cpp:226-237。用 refcap 导出本机 accent.txt 可得到真实 7 色。

## 运行参数（fluent-demo.exe）
`--theme=dark` · `--accent=#基色,#L1,#L2,#L3,#D1,#D2,#D3` · `--no-mica` · `--force-no-dwm` · `--simulate-missing=dwmapi.dll,imm32.dll,shcore.dll` · `--no-animations`

## 自动对比
`fluent-headless --controls <目录>`（本库 264 张）＋ `tools/refcap`（WinUI 3 参考，未验证）＋ `tools/compare.py`（差异报告）。

## 构建
- Linux 交叉：`tools/build-win.sh`（nightly + rust-src + xwin）。Windows 原生：VS Build Tools 后 `cargo +nightly build --release -Zbuild-std=std,panic_abort --target x86_64-win7-windows-msvc`。
- 离屏渲染（任何平台）：`cargo +nightly run --release --bin fluent-headless -- out/`（`FLUENT_FONT_DIR` 指定字体目录）。


## 第三方来源
- microsoft-ui-xaml（MIT）：控件样式与动画数值来源。
- Windows Community Toolkit（MIT，© .NET Foundation and Contributors）：SettingsCard 样式与行为，副本见 upstream/ctk/。
- Fluent UI System Icons（MIT）：无 Segoe Fluent Icons 时的图标回退。
- Selawik（SIL OFL 1.1）：无 Segoe UI 时的字体回退。

## 许可证
FluentRS 以 MIT 许可证发布（见 LICENSE）。第三方设计数据来源、随包资源与静态链接 crate 的许可证见 THIRD_PARTY_NOTICES.md
（由 tools/gen_notices.py 生成；上游许可证副本在 upstream/licenses/）。
