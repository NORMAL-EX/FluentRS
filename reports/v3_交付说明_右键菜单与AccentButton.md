# v3 交付：TextBox 右键菜单 + AccentButton

## 1. TextBox 右键菜单（TextCommandBarFlyout）
**依据**（microsoft-ui-xaml @ 1ca29b7d）：
- 命令集合与顺序：controls/dev/CommandBarFlyout/TextCommandBarFlyout.cpp:296-319（鼠标右键时 InputDevicePrefersPrimaryCommands()=false → 剪切/复制/粘贴与撤消/恢复/全选全部是 SecondaryCommands，只显示溢出菜单）、:357-393（GetTextBoxButtonsToAdd：有选区→剪切/复制；剪贴板可粘贴→粘贴；可撤消/可恢复→撤消/恢复；有文字→全选）。
- 文字：CommandBarFlyout/Strings/en-us 与 zh-CN/Resources.resw（系统界面语言为中文时显示 剪切/复制/粘贴/撤消/恢复/全选，否则英文）；快捷键文字 Ctrl+X/C/V/Z/Y/A。
- 图标：StandardUICommand_Partial.cpp 的 Symbol（Cut/Copy/Paste/Undo/Redo/SelectAll），码位取自 EnumValueTable.g.h；Win11 上用系统 Segoe Fluent Icons 原字形，否则用随包 Fluent UI System Icons 矢量（cut / copy / clipboard_paste / arrow_undo / arrow_redo / select_all_on）。
- 外观：CommandBarFlyoutAppBarButtonStyle(Base) 的 OverflowWithMenuIcons / KeyboardAcceleratorTextVisible / OverflowNormal·PointerOver·Pressed 状态（图标 16×16、边距、标签内边距、快捷键列右对齐且同宽、悬停/按下底色与前景）；容器：CommandBarFlyoutCommandBarOverflowPresenterStyle（ItemsPresenter Margin、MinWidth/MaxWidth）+ CommandBarFlyoutBorderBrush/BorderThemeThickness + OverlayCornerRadius。
- 背景：WinUI 用 DesktopAcrylicBackdrop（AcrylicBrush_themeresources.xaml："AcrylicBackgroundFillColorDefaultBackdrop"，CommandBarFlyoutBackground 为透明）。本库：Win11 22H2+ 且 DWM 开启 → 独立弹出窗口 + DWMSBT_TRANSIENTWINDOW 系统亚克力 + DWM 圆角；其它系统 → 分层窗口（逐像素 Alpha，圆角）+ AcrylicBackgroundFillColorDefaultBrush 的 FallbackColor 纯色。
**交互**：右键点在选区外→插入点移到点击处、在选区内→保留选区；Shift+F10/菜单键在插入点打开；↑↓ 选择、Enter/Space 执行、Esc 关闭；点击窗口其它位置、窗口失活、移动/改尺寸时关闭（light dismiss）。新增"恢复"（Ctrl+Y）重做栈。
**离屏渲染**：scene/textbox_context_menu_{light,dark}_150.png（回退外观）。

## 2. AccentButton（AccentButtonStyle）
- 依据：Button_themeresources.xaml:235-298（AccentButtonStyle：OuterBorderEdge 背景、AccentButton* 画刷、BrushTransition 0:0:0.083）。
- 关键语义：AccentButtonStyle 只设置了前景/背景/边框/圆角/模板，Padding、BorderThickness、字体、焦点框边距等来自 Button 的默认样式（:153 隐式样式 BasedOn DefaultButtonStyle）——依赖属性优先级"显式 Style > 默认样式"，已在 res.rs setter() 中实现。
- 演示页：Button 区第二行（Accent button / Disabled accent button）；逐控件对比图 controls/accentbutton_*（5 状态 × 浅/深 × 4 DPI）；refcap 已同步加入 AccentButton。

## 3. 剩余差异（未验证项）
- 弹出窗口没有实现 CommandBarFlyout 的打开/关闭动画（源码中由 CommandBarFlyoutCommandBar.cpp 代码驱动，参数尚未提取）。
- Win11 系统亚克力用的是 DWM 的瞬态窗口亚克力（DWMSBT_TRANSIENTWINDOW），WinUI 用 DesktopAcrylicController；两者同属系统亚克力，色调/亮度参数可能略有差异；DWM 圆角窗口是否自带阴影未实机确认（WinUI 用 ThemeShadow）。
- 非 Win11 系统：回退外观无阴影（遵循"DWM 不可用时降级为纯色"）。
- 弹出窗口按主窗口 DPI 缩放；跨显示器 DPI 不同时未处理。
- 全部交互与窗口行为均未在 Windows 实机验证。

## 4. 请在实机上验证
1. TextBox 中右键：有选区/无选区/空文本时菜单项分别正确；中文系统显示中文标签。
2. Win11：菜单背景为半透明亚克力、圆角、边框正确；Win10/Win7/PE：纯色圆角菜单。
3. 菜单项悬停/按下底色、快捷键列对齐；↑↓/Enter/Esc；点外部关闭。
4. 剪切/复制/粘贴/撤消/恢复/全选执行结果正确（与 Ctrl 快捷键一致）。
5. AccentButton：悬停/按下渐变、禁用外观、Tab 焦点框，与 WinUI 对比。

体积（v3）：x64 1485312 字节，x86 1362944 字节；静态导入仍只有 KERNEL32.dll，无高于 Win7 的必需 API。
