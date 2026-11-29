# NavigationView 调研笔记（下一轮实现用；本轮未实现控件本身）

来源：microsoft-ui-xaml @ 1ca29b7d。以下数值均已由 tools/extract_tokens.py 抽取进 gen/tokens.rs（带 file:line），或在此注明源码行。

## 已就绪的素材
- 样式：STYLE_NAVVIEW（NavigationView.xaml:3 隐式样式）、STYLE_NAVVIEW_ITEM（:420）、STYLE_NAV_ITEM_PRESENTER_LEFT（NavigationView_themeresources.xaml:440
  MUX_NavigationViewItemPresenterStyleWhenOnLeftPane）、STYLE_NAV_PANE_TOGGLE（:270 PaneToggleButtonStyle）、STYLE_SPLITVIEW（SplitView_themeresources.xaml:39）。
  抽取器新增"隐式样式（只有 TargetType）"查找。
- 动画图标（LottieGen，MIT）：汉堡按钮 AnimatedGlobalNavigationButtonVisualSource、设置 AnimatedSettingsVisualSource、返回 AnimatedBackVisualSource，
  已转换为 gen/anim_globalnav.rs / anim_settings.rs / anim_back.rs；转换器与运行时新增 Visual.Opacity（含动画）支持。

## 尺寸与画刷（NavigationView_themeresources.xaml / SplitView_themeresources.xaml）
- 紧凑窗格 48（NavigationViewCompactPaneLength :208）；展开窗格 320（SplitViewOpenPaneThemeLength :5）；图标列宽 40（:209）。
- 条目：最小高 36（:217）；外边距 4,2,4,2（NavigationViewItemButtonMargin :228）；圆角取 NavigationViewItem 样式；图标 16（:219）；
  文字边距 4,-1,8,-1（:251）；ContentGrid 右边距 14；图标列宽 = 紧凑宽 − 8（NavigationViewItemPresenter.cpp:296）。
- 选中指示条 3×16、圆角 2、强调色（:220-222、:48）。
- 汉堡按钮 40×36（:205-206）；ButtonHolderGrid 边距 0,4,0,4（:232）；窗格内容边距 -1,3,-1,3（:233）；按钮宽 = 紧凑宽 − 8（NavigationView.cpp:2041）。
- 内容区：背景 NavigationViewContentBackground、边框 1,1,0,0（:234）、左上圆角 8（:263）；Header 边距 56,44,0,0（:239）。
- 展开窗格背景 NavigationViewExpandedPaneBackground（透明，Win11 风格）。
- 条目状态（PointerOver / Pressed / Selected / PointerOverSelected / PressedSelected）：LayoutRoot 背景、图标与文字前景；Disabled：整体不透明度。

## 动画
- 窗格展开（SplitView_themeresources.xaml:355-381，ClosedCompactLeft→OpenInlineLeft）：内容 TranslateX 从 −(展开宽−紧凑宽) 到 0，0.19999s，
  KeySpline 0,0.35,0.15,1；窗格裁剪 TranslateX 同幅度，0.2s。
- 窗格收起（:382-405）：内容 TranslateX 从 +(展开宽−紧凑宽) 到 0，0.19999s；窗格裁剪 0 到 −(展开宽−紧凑宽)，0.2s。
- 选中指示条（NavigationView.cpp:2296-2340、2410-2460）：同层级时旧、新两个指示条同时播放 600ms 动画——
  位置在 1/3 处（200ms）一步跳到终点；纵向缩放 0→1/3 由 1 拉伸到 (距离/16 + 1)（三次贝塞尔 (0.9,0.1)(1.0,0.2)），1/3→1 收回到 1（(0.1,0.9)(0.2,1.0)）；
  缩放中心 200ms 时从顶端跳到底端（向下移动时）；旧指示条 1/3 后按 (0.1,0.9)(0.2,1.0) 淡出。

## 下一轮还需读的源码
- NavigationView.cpp 中窗格各行的高度与可见性（汉堡按钮行、TopPadding、AutoSuggestArea、页脚/设置项位置）。
- NavigationViewItem 模板（NavigationView.xaml:420-500）与标题文字样式。
