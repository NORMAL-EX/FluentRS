# v6 交付：SettingsExpander（Select Card / 可展开卡片）

## 依据
Windows Community Toolkit（MIT）CommunityToolkit/Windows@656fd357 components/SettingsControls/src/SettingsExpander/SettingsExpander.xaml（副本 source/upstream/ctk/）：
- DefaultSettingsExpanderStyle（:52-123）：模板就是一个换了样式的 Expander——头部放一张不可点击的 SettingsCard（本地值：Padding=SettingsExpanderHeaderPadding 16,16,4,16、
  Background=Transparent、BorderThickness=0，:86-95），内容区是纵向堆叠的条目（ItemsRepeater + StackLayout Vertical）；Expander 的 MinHeight/CornerRadius
  绑定到 SettingsExpander 自身（SettingsCardMinHeight 68、ControlCornerRadius）。
- SettingsExpanderExpanderStyle（:125-296）：内容区 Padding 0、MinHeight 16、边框 1,0,1,1；展开/折叠动画与 WinUI Expander 相同（333ms / 167ms，KeySpline 同）。
- SettingsExpanderHeaderDownStyle（:297-582）：头部背景/边框随状态取 SettingsCard 系列画刷；箭头区 32×32、Margin 0,0,8,0；箭头 AnimatedIcon 16×16（复用已转换的 AnimatedChevronUpDownSmall 动画）。
  Checked/Disabled 状态模板未设置头部背景，按 WinUI 规则回落到 ToggleButton 默认样式的 ToggleButtonBackground（源码如此，照做）。
- 条目：DefaultSettingsExpanderItemStyle（:25-35，BasedOn DefaultSettingsCardStyle）——上边框 0,1,0,0 作分隔线、MinHeight 52、Padding 58,8,44,8、无圆角；
  可点击条目 ClickableSettingsExpanderItemStyle（:36-42）Padding 58,8,16,8。

## 实现要点
- Expander 实现改为"样式可换"：同一份代码既是 WinUI Expander，也是 SettingsExpander 内部的 Expander（只是换了两套样式与本地值）。
- SettingsCard 支持"样式 + 本地值"：同一份卡片代码用于普通卡、SettingsExpander 头部卡、条目卡。
- Expander 内容区现在可以放真实子控件（按钮、复选框、可点击卡片）：内容层整体平移并裁剪实现滑入/滑出；折叠时内容区控件不接受鼠标、不参与 Tab 导航。
- 演示页"SettingsExpander"区：头部（图标 + 标题 + 描述）+ 三个条目（带按钮、带复选框、可点击）。离屏图 scene/settingsexpander_expanded_{light,dark}_150.png。
- 回归：264 张逐控件图与 v5 逐像素比较 0 差异。

## 剩余差异（未验证 / 未实现）
1. ItemsHeader / ItemsFooter、条目自定义模板（ItemTemplate）未提供；条目只支持 SettingsCard。
2. SettingsCard 文字换行仍未实现（单行）。
3. 演示宽度固定 640。
4. 未在 Windows 实机运行；refcap 未加入 SettingsExpander。

## 请在实机上验证
1. 点击头部空白处展开/折叠；点击条目里的按钮/复选框不应触发展开/折叠。
2. 头部悬停/按下背景变化（83ms 渐变来自 SettingsCard 的 BrushTransition——此处头部背景由 ToggleButton 状态直接切换，观察是否与 WinUI 一致）。
3. 折叠状态下 Tab 不应进入条目；展开后可 Tab 到条目内的按钮、复选框、可点击条目。
4. 浅色/深色、各 DPI 下分隔线与圆角。

体积（v6）：x64 1657856 字节，x86 1509888 字节；静态导入仍只有 KERNEL32.dll，无高于 Win7 的必需 API。
