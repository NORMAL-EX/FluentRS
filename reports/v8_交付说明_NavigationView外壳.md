# v8 交付：NavigationView（自动折叠）+ 演示外壳 + 右键菜单配色 + 深浅色切换提速

全部改动未在 Windows 实机运行过，一律"未验证"。

## 1. NavigationView（crates/fluent/src/nav.rs）
PaneDisplayMode=Auto，按窗口宽度自动切换（NavigationView.cpp:1624-1703、:3077-3104）：
- 宽 ≥ 1008 → Expanded（SplitView CompactInline）；宽 < 641 → Minimal（Overlay）；其余 Compact（CompactOverlay）。
  阈值默认值 controls/dev/Generated/NavigationView.properties.cpp:101 / :145；OpenPaneLength 320（:343），
  实际为 min(宽, 320)（NavigationView.cpp:1604-1613）。
- 开合规则：Expanded→Compact、进入 Minimal 时收起窗格；回到 Expanded 时重新打开，除非用户用汉堡按钮关过（m_wasForceClosed，
  cpp:1680-1703、:1872-1885）；非 Expanded 下点条目后收起（cpp:5293-5299）；浮层打开时点窗格外收起（LightDismissLayer）。
- 窗格动画（SplitView_themeresources.xaml）：
  - Expanded 展开（:355-381）：栏宽立即 320；内容 TranslateX −272→0（SplitViewPaneAnimationOpenPreDuration 0.19999s，:11）；
    窗格裁剪 −272→0（SplitViewPaneAnimationOpenDuration 0.2s，:10）；KeySpline 0,0.35,0.15,1。
  - Expanded 收起（:382-405）：栏宽立即 48；内容 +272→0；裁剪 0→−272；ListSizeCompact 在 PaneClosing 时生效（cpp:1977-1986）。
  - Compact 浮层（:111-140 / :229-258）：裁剪 −272→0 用 0.35s，关闭 0.12s，KeySpline 0.1,0.9,0.2,1.0。
  - Minimal 浮层（:55-79 / :177-199）：PaneTransform −320→0 用 0.35s，关闭 0.12s。
- 窗格结构（NavigationView.xaml:289-389）：PaneRoot 边框 1 + PaneContentGrid 外边距 −1,3；第 1 行返回按钮行 40（非 Overlay 且显示
  返回按钮，cpp:5178-5196）；第 2 行 MinHeight NavigationViewPaneHeaderRowMinHeight=40（xaml:30-35）；页脚贴底，
  FooterContentBorder 外边距 0,0,0,4；条目都放得下时分隔线折叠（cpp:1705-1850）。ListSizeCompact 时窗格内容宽 = 48（xaml:84）。
- 浮层状态 PaneOverlaying 当且仅当 IsPaneOpen 且 CompactOverlay/Overlay（cpp:5523-5535）：背景 NavigationViewDefaultPaneBackground、
  边框 NavigationViewItemSeparatorForeground、右侧圆角 RightCornerRadiusFilter(OverlayCornerRadius)；否则背景
  NavigationViewExpandedPaneBackground（透明）、边框透明（xaml:146-151）。
- 按钮栏：返回按钮 NavigationBackButtonNormalStyle（NavigationBackButton.xaml:6 起，Minimal 用 SmallStyle 外边距 4,2,0,2），
  宽 = CompactPaneLength−8（cpp:2029-2049），默认可见且禁用（idl:244、cpp:2119-2123）；汉堡按钮 PaneToggleButtonStyle
  （themeresources:270-333），宽 = CompactPaneLength（cpp:5038-5079），返回按钮可见时上边距 40、Overlay 时左边距 40（cpp:5380-5389）。
  Minimal 且窗格打开时显示关闭按钮（cpp:2096-2117）。三个图标都是 AnimatedIcon（汉堡 / 返回 / 设置）。
- 条目：MUX_NavigationViewItemPresenterStyleWhenOnLeftPane（themeresources:440-631）；LayoutRoot 最小高 36、外边距 4,2、
  圆角 = NavigationViewItem.CornerRadius（ControlCornerRadius，NavigationView.xaml:432 → 模板 TemplateBinding）；图标列宽
  CompactPaneLength−8（NavigationViewItemPresenter.cpp:296）；PointerStates 6 态 + Disabled（整体不透明度
  ListViewItemDisabledThemeOpacity）+ ClosedCompactAndTopLevelItem；系统焦点框。
- 选中指示条（cpp:2239-2460，常量 :2218-2221）：600ms；位置在 0.333 处单步跳到目标；纵向缩放 0→0.333 拉伸到
  距离/16+1（缓动 0.9,0.1,1.0,0.2）、0.333→1 收回（0.1,0.9,0.2,1.0）；缩放中心 200ms 时由顶端换到底端（向下时）；
  旧指示条 0.333 后淡出。注意源码中位置在 199.8ms 跳变、中心在 200ms 跳变，中间 0.2ms 有错位，本库与之一致。
- Header：NavigationViewTitleHeaderContentControlTextStyle（themeresources:1086-1092：SemiBold 28、外边距 56,44,0,0），
  Minimal 改用 NavigationViewMinimalHeaderMargin −24,44,0,0 并加 ContentLeftPadding（cpp:5081-5150）。
- 内容区：ContentGrid 边框 1,1,0,0、左上圆角 8、背景 LayerFillColorDefault、边框 CardStrokeColorDefault（xaml:392）；
  Minimal 改用边框 0,1,0,0、圆角 0（themeresources:235/:265）。

## 2. 演示外壳（scene.rs）
整个演示程序改为 NavigationView：菜单 Button / CheckBox / TextBox / SettingsCard / Expander / ContentDialog，页脚 Settings
（主题、强调色、Mica、禁用示例、关于与环境信息）。页面图标为 SymbolIcon（EnumValueTable.g.h satSymbol 码位），
无 Segoe Fluent Icons 时用 Fluent UI System Icons 矢量（新增 7 个映射，tools/build_icons.py）。

## 3. 动画图标：设置图标在 v6.1/v7 中同样为空（已修）
AnimatedSettingsVisualSource 的几何是 D2D GeometryGroup（Geometry_0 由 Geometry_1..4 组成），转换器不认识，静默输出空路径。
已支持 GeometryGroup（只接受 D2D1_FILL_MODE_WINDING），并对"无图形的几何"报错。其他 4 个图标转换结果逐字节不变。

## 4. 右键菜单配色（针对你 v7 的截图）
本库 #545454 / 原版 #2C2C2C（边框本库 #606060 / 原版 #3B3B3B）。源码中 CommandBarFlyout 用 DesktopAcrylicBackdrop
（CommandBarFlyout_themeresources.xaml:110、AcrylicBrush_themeresources.xaml:54/106），它的系统默认亚克力参数不在 muxc 源码里；
v7 用的 DWM 瞬态亚克力与之不符。现改为 AcrylicBackgroundFillColorDefaultBrush 的 FallbackColor（AcrylicBrush_themeresources.xaml:43
深色 #2C2C2C / :95 浅色 #F9F9F9）不透明背景，边框仍为 CommandBarFlyoutBorderBrush（ControlStrokeColorDefault），
与你的原版截图逐像素一致（#2C2C2C 背景 + #3B3B3B 边框）。Win11 上用 DWM 圆角（带系统阴影），其他系统分层窗口自绘圆角。

## 5. 深浅色切换提速
v7 每次切换都重设 Mica、圆角与扩展边框（DWM 重建背景），现在只改标题栏深色属性并立即重绘；切换那一帧不播放画刷过渡，颜色直接到位
（WinUI 主题切换时是否播放 BrushTransition 未在源码中找到依据，列入剩余差异）。

## 6. 验证
- 回归：264 张与 v7 逐像素 0 差异；新增 NavigationView 状态图 128 张（条目 8 态、汉堡 4 态、返回 4 态 × 浅深 × 4 DPI）。
- Wine 11（WineHQ）下运行 Windows 版 fluent-headless.exe：392 张逐控件图与 Linux 原生输出逐像素一致（CPU 光栅路径相同的直接证据）。
- 性能 `fluent-headless --bench`（外壳整帧渲染，窗格开合 + 指示条 + 悬停循环，240 帧，本沙箱 1 个 vCPU）：
  Linux 100% 平均 3.0 ms / 150% 5.9–6.4 ms / 200% 8.9–9.6 ms；Wine 下 Windows 版 100% 3.3 ms / 150% 6.6–7.5 ms / 200% 10.0–10.3 ms，
  200% 最大帧 17.4 ms（偶尔超过 60fps 预算）。实机窗口呈现（StretchDIBits）不在此数据内。
