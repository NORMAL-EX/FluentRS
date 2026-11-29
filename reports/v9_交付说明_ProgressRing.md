# v9 交付：ProgressRing（加载圈）+ 加载圈局部重绘

全部改动未在 Windows 实机运行过，一律"未验证"。

## 1. ProgressRing（crates/fluent/src/progress.rs）
- 样式：controls/dev/ProgressRing/ProgressRing.xaml（隐式样式：Width/Height 32、MinWidth/MinHeight 16、Foreground=ProgressRingForegroundThemeBrush
  即 AccentFillColorDefaultBrush、Background=ProgressRingBackgroundThemeBrush 即 ControlFillColorTransparentBrush，ProgressRing_themeresources.xaml）。
- 模板只有 AnimatedVisualPlayer（Stretch=Fill）。动画来自源码 AnimatedVisuals/ProgressRingIndeterminate.cpp 与 ProgressRingDeterminate.cpp
  （LottieGen 生成，MIT），经 tools/lottie2rs.py 逐项转换为 gen/anim_ring_indeterminate.rs / anim_ring_determinate.rs：
  - 不确定：80×80，2 秒循环（c_durationTicks 20000000）；外层 ContainerShape 缩放 5 倍并旋转 0→450→900 度（缓动 0.167,0.167,0.833,0.833）；
    两段圆弧（半径 7、描边 1.5、圆头）前半周期 TrimEnd 0→0.5、后半周期 TrimStart 0→0.5，两条前景画刷的不透明度在中点互换。
  - 确定：32×32；Value 增大时 PlayAsync(from, to) 按 PlaybackRate 1 播放这一段，减小时直接 SetProgress（ProgressRing.cpp:305-325）。
  - IsActive=false → Inactive 状态 LayoutRoot.Opacity=0（ProgressRing.xaml:20-24）；不确定模式 PlayAsync(0, 1, loop)（ProgressRing.cpp:338-341）。
  - 主题色通过 _theme 属性集传入 Foreground / Background（ProgressRing.cpp:259-300）。
- 转换器新增：CompositionEllipseGeometry、带 Opacity0 属性动画的主题画刷与 Background 画刷、Scale 向量动画、宽松的函数缩进与 E 指数写法；
  TransformMatrix 与 Rotation/Scale 同时出现时按"先旋转缩放、后 TransformMatrix"合成（依据：ProgressRingIndeterminate 的 ContainerShape
  只有这种次序才是绕圆心旋转），TransformMatrix 与 Offset 同时出现仍报错。其余 5 个图标转换结果语义不变（回归 0 差异）。

## 2. 低配机器也流畅：只重绘加载圈那一小块
- 平台层（win32.rs）保留"不含加载圈的底图"和帧缓冲，跨帧复用，不再每帧分配整窗画布。
- 动画循环中，如果自上次整帧以来没有任何消息（鼠标、键盘、定时器、尺寸变化都会标记脏），并且只有加载圈在动、没有对话框或浮层窗格挡住，
  每帧只做三件事：把加载圈所在矩形从底图拷回、画加载圈、只把这几小块送到窗口。32×32 的加载圈在 200% 下是 64×64 像素，
  每帧工作量与窗口大小无关。帧节奏仍由 DwmFlush 跟随垂直同步；没有 DWM 时 Sleep(15)（定时精度约 15.6ms，见剩余差异）。
- 其它情况（悬停、点击、导航栏动画、对话框）照旧整帧重绘，结果与之前相同。

## 3. 演示页
导航栏新增 ProgressRing 页（Symbol.Sync，EnumValueTable.g.h 57623）：16 / 32 / 48 三种尺寸的不确定加载圈 + IsActive 开关；
确定加载圈（Value 70）+ "Value - 10 / Value + 10" 按钮。新增图标回退映射：Sync、Important、Cancel 与 InfoBar 五个状态字形（为下一版准备）。

## 4. 验证
- 回归：392 张与 v8 逐像素 0 差异；新增加载圈状态图 40 张（16/32/48 不确定、确定 70、未激活 × 浅深 × 4 DPI）。
- 逐帧：reports/scene/progressring_indeterminate_{light,dark}_x4.png（2 秒内 9 帧，放大 4 倍）、page6_progressring_*_150.png。
- 椭圆路径起点取 12 点钟方向顺时针（与 Lottie 一致）；Composition 椭圆的真实起点未核实，只影响旋转相位，不影响圆弧长度与转速。
