# OxPin 架构

OxPin 使用共享的 Rust 工作区和 GPUI Kit 界面，在 Windows、macOS 和 Linux 上运行。入口在 [main.rs](../crates/oxpin/src/main.rs)，由同一个主线程处理窗口与当前平台支持的托盘和热键事件。截图、控件探测、文字识别和文件写入在后台执行。

## 平台差异

- macOS 使用 ScreenCaptureKit 获取屏幕内容，按触发屏幕倍率合成扩展桌面。每个屏幕的窗口显示同一个编辑器的不同部分，快捷识字结果回到创建编辑器的窗口，退出时一起关闭。吸附读取辅助功能几何，识字调用 Vision。
- Linux X11 通过 RandR 枚举输出。Wayland 通过桌面门户获取授权图像，或在 Sway 读取焦点输出。系统快捷键执行 [Linux 命令入口](../crates/oxpin/src/linux_actions.rs)，由用户会话中的实例接收操作码。GNOME 和 KDE 将 AT-SPI 窗口坐标与图像边缘对齐，结果不唯一时允许手动框选。
- Linux 预览安装包按需加载 ONNX Runtime，在带网格线的小表格中使用 PP-OCRv5。普通文本、缺少模型或复杂版面走 Tesseract。

## Windows 上的一次截图

1. 启动时预建隐藏的渲染窗口，等待热键或托盘事件。收到请求后按设置延迟，采样光标位置，启动虚拟桌面捕获和控件探测。
2. [捕获后端](../crates/oxpin-capture/src/gdi.rs) 用 GDI 从虚拟桌面左上角读取所有屏幕，生成自上而下的 BGRA 缓冲。覆盖层使用这份冻结帧，绘制选框、控件和标注，无全屏暗色蒙层。
3. [探测线程](../crates/oxpin-system/src/uia.rs) 合并窗口、子窗口和 UI Automation 的几何边界。常见原生叶子控件直接使用 HWND 边界，避免为一个按钮同步遍历整个窗口。首次定位复杂控件时，先通过 `ElementFromPointBuildCache` 检查光标处控件的所属进程、类型、可见性和边界。通过校验的具体控件先行显示，再用 `ElementFromHandleBuildCache` 缓存控件树，补齐父层级和移动候选。取图前已返回的候选按截图会话交给首帧，其余结果按会话和窗口缓存，对延迟提供信息的应用补查一次。必要时尝试 MSAA。光标请求队列只保留最新位置。
4. [选区](../crates/oxpin-ui/src/overlay/selection.rs) 以逻辑像素绘制。虚拟桌面允许负坐标，吸附结果先减去桌面原点，拖动和标注使用物理像素。工具栏及 OCR 面板按显示器边界定位。导出时用窗口缩放比例映射到物理像素，裁剪到冻结帧边界。滚轮在包含当前控件的各层矩形间切换。
5. [导出线程](../crates/oxpin/src/controller.rs) 转换选区的颜色通道，通过 [标注引擎](../crates/oxpin-annotate/src/lib.rs) 合成 RGBA 图片。复制只写剪贴板。保存会独占创建 PNG，文件重名时递增后缀，再写入本地历史。

## 识字走独立路径

[识字面板](../crates/oxpin-ui/src/overlay/ocr.rs) 从冻结帧裁剪选区，只合成纯色遮盖。[OCR 模块](../crates/oxpin-ocr/src/lib.rs) 对副本进行灰度转换，按需反相或放大。[混排识别](../crates/oxpin-ocr/src/mobile.rs) 对宽不超过 2,048、高不超过 420 像素的简单选区尝试分行，最多六行。新配置在启动后用空白图预热 Windows ML，随后释放未使用的会话。若此时触发识别，工作线程复用同一会话。也可以显式选按需或常驻。快捷识字在首帧绘制后与框选并行加载。加载时校验同目录下模型和字典的 SHA-256，再通过 Windows ML 建立可复用的 CPU 会话。模型输入按行缩放到 48 像素高，按 CTC 规则去重。低置信度、模型缺失或复杂版面交由 Windows.Media.Ocr 识别整个选区，短条文字使用三倍双三次插值。识别失败时保留选区。取消面板会丢弃迟到的回调，避免覆盖剪贴板。

## 标注和贴图

拖动时复用已经绘制的路径。滤镜和文字在后台合成，编辑状态变化时取消过期预览。纯色遮盖在滤镜前后各应用一次，避免局部放大或其他效果带出被遮盖的内容。导出时使用原始尺寸重新合成。

[贴图管理器](../crates/oxpin-ui/src/pin.rs) 接收裁剪后的合成图或剪贴板内容。含有可编辑标注的贴图会在内存中另外保留裁剪后的底图和标注对象。只要标注中有纯色遮盖、马赛克或模糊，导出线程就只传递合成图。每个贴图通过独立窗口管理位置、透明度、穿透和分组，缩放不修改原始像素。再次编辑时使用中性底色，避开重新读取桌面。贴图的复制与保存复用导出线程。

## 滚动截图与导出预览

[滚动控制器](../crates/oxpin-ui/src/studio/scroll.rs) 保存目标窗口和选区，负责暂停、取帧和自动滚动。[拼接模块](../crates/oxpin-output/src/stitch.rs) 对齐相邻帧并更新分块文档。撤销和导出快照共享已有图块。[导出预览](../crates/oxpin-ui/src/studio/mod.rs) 使用独立的编码与保存流程，直接导出不会写入常规截图历史。

## 选区助手与可选 AI

[选区助手](../crates/oxpin-ui/src/insight/mod.rs) 接收裁剪并合成后的图片。后台先定位文字块，再根据文字和位置生成隐私候选与表格。定位、遮盖和表格识别在本机执行。

[模型与动作](../crates/oxpin-ui/src/insight/assistant.rs) 将模型、提示词、对话历史和图片组织为待确认的请求。用户确认后才交给 [HTTP 客户端](../crates/oxpin-ai/src/client.rs)。请求取消时停止接收响应。原位翻译校验返回的段落数，再按原文字块的位置绘制译文。密钥由 Windows 凭据管理器保存，模型与动作配置单独保存在 `ai.json`。

## 模块边界

| Crate | 负责的内容 |
| --- | --- |
| `oxpin` | 启动、消息路由、捕获调度、剪贴板和 PNG 导出 |
| `oxpin-ui` | GPUI Kit 1.2.0 设置页、主题、冻结层、贴图、工具栏、识字面板、选区助手与导出预览 |
| `oxpin-system` | 窗口定位、热键、托盘、控件探测和开机自启 |
| `oxpin-native` | macOS 和 Linux 的原生捕获、辅助功能、凭据与识字接口 |
| `oxpin-capture` | 虚拟桌面布局、取图、像素格式和裁剪 |
| `oxpin-annotate` | 标注模型、几何和栅格合成 |
| `oxpin-ocr` | 本机模型、系统识别引擎、图像预处理和文字定位 |
| `oxpin-output` | 拼接、编码、条码识别、隐私候选和表格导出 |
| `oxpin-ai` | 模型与动作配置、凭据存取、请求与响应处理 |
| `oxpin-config` | 配置默认值、JSON 持久化和文件名模板 |
| `oxpin-storage` | SQLite 保存历史 |

参见[测试与性能测量](TESTING.md)和[本地数据与隐私](../PRIVACY.md)。
