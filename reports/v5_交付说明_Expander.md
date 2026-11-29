# v5 交付：Expander（WinUI 原生）

## 依据（microsoft-ui-xaml @ 1ca29b7d）
- controls/dev/Expander/Expander.xaml（DefaultExpanderStyle）：MinHeight 48（ExpanderMinHeight）、内容区 Padding 16、内容边框 1,0,1,1（ExpanderContentDownBorderThickness）、
  内容只保留下圆角、展开时头部只保留上圆角（Top/BottomCornerRadiusFilterConverter）。
- 展开/折叠动画（ExpandStates，模板 :62-90，运行时直接读取生成的 Storyboard 数据）：
  展开 ExpandDown——内容 TranslateY 从 −内容高度 到 0，333ms，KeySpline 0,0,0,1；
  折叠 CollapseUp——TranslateY 从 0 到 −内容高度，167ms，KeySpline 1,1,0,1，167ms 时内容折叠、布局收回。内容裁剪在第 1 行内（模板注释：合成裁剪由代码施加）。
- Expander_themeresources.xaml（ExpanderHeaderDownStyle，头部 ToggleButton）：Padding 16,0,0,0；箭头区 32×32、Margin 20,0,8,0；箭头 12×12；
  各状态（Normal / PointerOver / Pressed / Disabled 及 Checked 系列）的头部边框、文字、箭头前景、箭头区背景与边框全部来自模板。
- 箭头：AnimatedIcon + AnimatedChevronUpDownSmallVisualSource（LottieGen 生成，MIT）。tools/lottie2rs.py 扩展了"形状的缩放/旋转/位移动画"后完整转换：
  展开/折叠时箭头先停顿再旋转 180°，悬停/按下有上下位移的弹动；状态名（NormalOff/PointerOverOn…）与过渡标记全部来自源码，播放规则复用 CheckBox 已移植的 AnimatedIcon 状态机。
- 头部 ToggleButton 未在样式中设置的属性（焦点框等）按 WinUI 规则取 DefaultToggleButtonStyle（ToggleButton_themeresources.xaml:179-180）。

## 工具链改进（回归检查通过）
- 抽取器支持 `<VisualState.Storyboard>` 包装（Expander 的动画写在这种结构里）。
- Lottie 转换器支持形状的 Scale / Offset / RotationAngleInDegrees 及其进度绑定动画；CheckBox 勾选动画已用新转换器重新生成。
- 逐控件对比图（264 张）与 v4 逐像素比较：0 张有差异，说明这两处改动没有影响已交付控件。

## 演示页与离屏图
- "Expander"区：折叠的 Expander（与 WinUI Gallery 示例同文案）、默认展开的 Expander、禁用的 Expander。
- 动画逐帧：scene/expander_expand_f*.png（0/50/100/167/333/600ms）、scene/expander_collapse_f*.png（0/40/80/120/167/600ms）。

## 剩余差异（未验证 / 未实现）
1. 只实现向下展开（ExpandDirection=Down）；Up 方向未提供。
2. 头部和内容只支持文字，尚不能放任意子控件（SettingsExpander 需要时再扩展）。
3. 演示宽度固定 640（WinUI 默认 HorizontalAlignment=Left，宽度由内容决定）。
4. 没有使用 AnimatedIcon 的回退字形（关闭动画视觉时的 FontIcon），始终用 Lottie 几何。
5. 未在 Windows 实机运行；与 WinUI 的像素对比尚未做（refcap 未加入 Expander）。

## 请在实机上验证
1. 点击头部：内容从上方滑入（约 1/3 秒），箭头先停顿再翻转；再次点击：内容向上滑出后布局收回。
2. 悬停/按下头部：箭头区背景变化、箭头上下弹动。
3. Tab 聚焦头部出现焦点框；Space / Enter 切换；禁用项无响应。
4. 浅色/深色、100–200% DPI 下圆角与边框是否连贯（展开时头部下角变直角）。

体积（v5）：x64 1627136 字节，x86 1486848 字节；静态导入仍只有 KERNEL32.dll，无高于 Win7 的必需 API。
