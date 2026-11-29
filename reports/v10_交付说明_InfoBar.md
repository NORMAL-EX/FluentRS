# v10 交付：InfoBar（提示条）+ SymbolIcon 码位修正

全部改动未在 Windows 实机运行过，一律"未验证"。Wine 下的验证结果见第 5 节。

## 1. InfoBar（crates/fluent/src/infobar.rs）
- 依据：controls/dev/InfoBar 的 InfoBar.xaml（模板与视觉状态）、InfoBar_themeresources.xaml（颜色、尺寸、字形）、
  InfoBar.cpp（状态切换与关闭逻辑）、InfoBarPanel.cpp（标题 / 消息 / 操作按钮的横排与竖排）。数值全部来自 tools/extract_tokens.py 的输出。
- 四种严重性（Informational / Success / Warning / Error）：背景、图标底圆颜色、符号颜色、字形由视觉状态 Setter 决定（InfoBar.xaml:17-43）。
  图标是两个叠放的 TextBlock：先画底圆 F136（严重性颜色），再画符号 F13F / F13E / F13C / F13D（TextFillColorInverseBrush，浅色主题为白、深色主题为近黑）。
- 布局按模板结构计算：ContentRoot 边框 1 → 无名 Grid（MinHeight 48、左内边距 16、三列 Auto / * / Auto）→ 图标区（边距 0,16,14,16）、
  InfoBarPanel（右边距 16）、关闭按钮（38×38，边距 5，顶对齐）。
- InfoBarPanel 的排列逐行移植 MeasureOverride / ArrangeOverride（InfoBarPanel.cpp:8-158）：只有一项内容、总宽超过可用宽度、
  或任一项（含横排上边距）高于 48 时竖排；横排时最后一项拿到剩余宽度；首项的上/左边距不计。
- 标题、消息为 TextWrapping=WrapWholeWords：新增整词换行（text.rs `Fonts::wrap`），断点在空白之后与 CJK 表意字符前后，
  避头/避尾标点不断开，单词宽于行宽时整词溢出。
- 关闭按钮：Style 为 InfoBarCloseButtonStyle（BasedOn DefaultButtonStyle），模板沿 BasedOn 链取 DefaultButtonStyle 的模板；
  Button.Resources 把 ButtonBackground 等 12 个键映射到 AppBarButton*（InfoBar.xaml:128-175），所以平时透明、悬停浅色、按下时前景变淡。
  内容是 16×16 Viewbox 里的 SymbolIcon（Cancel）。按钮内容区只有 14 宽，16 宽的图标按 WinUI 规则居中并裁到布局槽
  （framework.cpp:1905-1913 needsClipBounds）。
- 行为：点关闭按钮 → IsOpen=false → InfoBarCollapsed（不占位）；IsClosable=false → 关闭按钮折叠；IsIconVisible=false → 图标区折叠；
  标题、消息、操作按钮都为空时 NoBannerContent（InfoBar.cpp:81-86、261-286）。InfoBar 自身不是 Tab 停靠点（IsTabStop=False），
  Tab 依次经过操作按钮、关闭按钮。

## 2. 提取脚本与生成数据
- tools/extract_tokens.py：
  - 加入 AppBarButton_themeresources.xaml（追加在列表末尾，已有键的解析顺序不变）。
  - 新增样式 InfoBarCloseButtonStyle。
  - 模板元素除 x:Name 外也识别 Name（InfoBar.xaml:127 的关闭按钮写的是 Name="CloseButton"）。
  - 新增模板内局部资源表 LOCALRES_*（`<X.Resources>` 主题字典中的别名）。
  - Symbol 类型资源按字符串提取（InfoBarCloseButtonSymbol = Cancel）。
  - 重新生成后，原有 933 个资源键的值逐一比对不变（唯一变化的 AppBarButtonHasFlyoutChevronVisibility 原为未解析的外部值，本库未使用）。
- 运行时（res.rs）：资源求值新增"元素作用域覆盖"（eval_rl），ThemeResource / StaticResource 先查元素自身的 Resources，再查全局主题字典；
  新增 template_style()：没有模板的样式沿 BasedOn 链找模板。

## 3. SymbolIcon 码位修正（影响导航栏图标、右键菜单图标）
- WinUI 的 SymbolIcon 不直接用 Symbol 枚举值取字形，而是先经 CSymbolIcon::ConvertSymbolValueToGlyph 把旧码位换成新码位
  （dxaml/xcp/core/core/elements/icon.cpp:461 起，共 197 项；例如 Accept 0xE10B → 0xE8FB、Cancel 0xE10A → 0xE711）。
  v9 及以前直接用枚举值，在装有 Segoe Fluent Icons 的 Win11 上可能取到旧码位的字形。
- 现在 tools/build_icons.py 从 icon.cpp 自动生成 symbol_glyph() 转换表；导航栏条目图标、右键菜单图标、InfoBar 关闭按钮都先转换再取字形。
  随包矢量图标按转换后的码位登记；回退图形本身不变（63 个图标几何逐项一致）。

## 4. 无 Segoe Fluent Icons 时的 InfoBar 图标
- 底圆 F136 用 Fluent UI System Icons 的实心圆；四个符号取"圆 + 镂空符号"实心图标中的镂空部分（去掉外接面积最大的外圈轮廓），
  与系统字形一样两层叠放、各用各的颜色。
- 与 v9 预留方案（先用反色画整圆、再用严重性颜色画复合图标）相比，不会在圆边缘出现一圈反色毛边。

## 5. 演示页
导航栏新增 InfoBar 页（Symbol.Important）。文案取自 WinUI-Gallery@6da9e3ab Samples/InfoBar/InfoBarPage.xaml 与 InfoBarPage.xaml.cs：
- 四种严重性各一条（Title / "Essential app message for your users to be informed of, acknowledge, or take action on."）。
- 选项：Is Open（全部打开/关闭）、Message Length（Short / Long）、Action Button（Button / None）、Is Icon Visible、Is Closable。
- 示例 2：可切换长短消息与 "Action" 按钮；示例 3：受 Is Icon Visible / Is Closable 控制。
- 选项行放在示例 2、3 之上，切换成长消息时选项不会被挤出窗口。窗口初始高度按最高页面计算，由 472 变为 525 DIP。

## 6. 验证
- 回归：原有 432 张控件状态图与 v9 逐像素一致（0 差异）。
- 新增 InfoBar 状态图 64 张：四种严重性、长消息 + 操作按钮（竖排）、关闭按钮悬停 / 按下、无图标无关闭按钮 × 浅深 × 4 DPI（reports/controls/infobar_*）。
- 整窗场景图全部变化属预期：导航栏多一个条目，窗口初始高度变了。新页面截图：reports/scene/page7_infobar_{light,dark}_150.png。
- Windows 版（x86_64-win7-windows-msvc 交叉编译）在 Wine 11.0 下运行 `fluent-headless.exe --controls`：496 张图（432 + 64）与 Linux 原生逐像素一致。
- 导入表（reports/import_check_*.txt）：exe 静态导入只有 kernel32.dll；高于 Win7 的必需函数：无。
- 渲染耗时（本沙箱 1 个 CPU，整窗一帧，窗口变为 1205×525 DIP 后重测）：
  Linux 原生 100% 约 4.0ms、150% 约 7.6ms、200% 约 13.2ms；Wine 下 100% 约 4.6ms、150% 约 9.1ms、200% 约 15ms，最慢一帧约 25ms
  （reports/bench_linux.txt、bench_wine11.txt）。加载圈页鼠标不动时仍只重绘加载圈小块，与 v9 相同。

## 7. 构建说明变化
- `tools/build_icons.py` 增加第 4 个参数：microsoft-ui-xaml 根目录（读取 icon.cpp 生成码位转换表）。
- `tools/extract_tokens.py` 参数不变；重新生成 tokens.rs 前后，原有资源值逐项不变。
