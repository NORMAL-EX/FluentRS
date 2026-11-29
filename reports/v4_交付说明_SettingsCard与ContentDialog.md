# v4 交付：SettingsCard（Card）+ ContentDialog（模态）

## 1. SettingsCard
**依据**：Windows Community Toolkit（MIT，© .NET Foundation and Contributors）CommunityToolkit/Windows@656fd357
- components/SettingsControls/src/SettingsCard/SettingsCard.xaml（副本在 source/upstream/ctk/，许可证 License-CommunityToolkit.md）：
  - 资源：SettingsCardPadding 16、SettingsCardMinHeight 68、SettingsCardMinWidth 148、BorderThickness 1、ControlCornerRadius 4、
    HeaderIcon 最大 20 / 边距 2,0,20,0、ActionIcon 最大 13 / 边距 14,0,0,0、描述字号 12（TextFillColorSecondaryBrush）、
    换行阈值 476 / 无图标阈值 286、内容换行行距 8。
  - 视觉状态：Normal / PointerOver / Pressed / Disabled（背景、边框、标题、图标前景），BackgroundTransition 0:0:0.083；
    ContentAlignmentStates 中的 Right / RightWrapped / RightWrappedNoIcon；ContentSpacingStates。
- SettingsCard.cs：只有 IsClickEnabled 时才响应指针与键盘并可 Tab 聚焦（:115-140）；ActionIcon 默认字形 \ue974（:71），仅在可点击时显示；
  Enter/Space 按下进入 Pressed、松开回 Normal（:141-160）。
- 抽取：tools/extract_tokens.py 新增对 `<Style.Setters>` 与 `win:` 前缀的支持，生成 STYLE_SETTINGS_CARD（含 file:line 溯源）。

**演示页**："SettingsCard" 区三张卡：带右侧按钮的普通卡、可点击卡（点击打开 ContentDialog）、禁用卡（右侧为禁用 CheckBox）。

## 2. ContentDialog（模态）
**依据**：controls/dev/CommonStyles/ContentDialog_themeresources.xaml（DefaultContentDialogStyle）
- 尺寸：MinWidth 320 / MaxWidth 548 / MinHeight 184 / MaxHeight 756，居中；ContentDialogPadding 24；标题 20px SemiBold，最多 2 行；标题下边距 12。
- 外观：遮罩 ContentDialogSmokeFill（#4D000000）；对话框背景 ContentDialogBackground；边框 ContentDialogBorderBrush 1px；圆角 OverlayCornerRadius 8；
  内容区 ContentDialogTopOverlay 背景 + 底部 1px 分隔线 ContentDialogSeparatorBorderBrush；按钮区背景同对话框背景。
- 按钮：Primary / Secondary / Close 三列（*、8、*、8、*），按钮横向拉伸；默认按钮（DefaultButtonStates）用 AccentButtonStyle。
- 动画（DialogShowingStates 的 VisualTransition）：显示——整体不透明度 0→1（线性 83ms），对话框缩放 1.05→1.0（250ms，KeySpline 0,0,0,1）；
  隐藏——不透明度 1→0（83ms），缩放 1.0→1.05（167ms），隐藏期间不接受输入；缩放中心为对话框中心。逐帧离屏图：scene/dialog_show_f*.png。
- 交互：显示期间所有输入只交给对话框；Tab/Shift+Tab 在按钮间循环；Enter 触发焦点按钮（初始焦点在默认按钮）；Esc 等同"无结果"关闭；关闭后焦点回到打开前的控件；
  显示期间右键菜单不会弹出。演示页"ContentDialog"区显示最近一次结果。

## 3. 剩余差异（未验证 / 未实现）
1. SettingsCard 标题/描述的 TextWrapping=Wrap 未实现（单行）；ContentAlignment 的 Left / Vertical 模式未在演示中提供。
2. SettingsCard 演示宽度固定 640（WinUI 中通常随容器拉伸）；参考截图工具 refcap 尚未加入 SettingsCard（需要 CommunityToolkit NuGet 包）。
3. ContentDialog 只支持纯文本内容；内容超过 MaxHeight 时没有滚动；FullDialogSizing、无遮罩模式、强调色边框未提供。
4. 内容区上角按外框内半径收进圆角——这是按 Border 圆角裁剪子元素的理解实现的，未与 WinUI 实机像素比对。
5. 初始焦点放在默认按钮（WinUI 的规则是内容中第一个可聚焦元素，纯文本时同样落在按钮上，但未实机确认）。
6. 动画缩放采用离屏位图双线性缩放；WinUI 用合成层缩放，两者在缩放过程中的文字锐度可能略有不同。
7. 以上全部只做了离屏渲染与编译检查，未在 Windows 实机运行。

## 4. 请在实机上验证
1. SettingsCard：普通卡悬停无变化；可点击卡悬停/按下背景渐变（83ms）、右侧箭头、Tab 焦点框、Enter/Space 触发；禁用卡整体变灰。
2. 把窗口缩窄到卡片宽度以下不适用（演示宽度固定）——如需验证换行布局请告诉我改为随窗口拉伸。
3. ContentDialog：点击"Show ContentDialog"或可点击卡；观察遮罩淡入、对话框从 1.05 缩回；Save 为强调色；Tab 循环、Enter、Esc；关闭动画与结果文字。
4. 浅色/深色、100/125/150/200% DPI 下对话框尺寸与圆角。

体积（v4）：x64 1564672 字节，x86 1434624 字节；静态导入仍只有 KERNEL32.dll，无高于 Win7 的必需 API。
