# OxPin 架构

OxPin 是 Windows 桌面应用。入口在 [main.rs](../crates/oxpin/src/main.rs)，由同一个主线程处理原生托盘、全局热键和 GPUI Kit 窗口。截图、控件探测、文字识别和文件写入在后台执行。

## 一次截图如何完成

1. 启动时预建隐藏的渲染窗口，等待热键或托盘事件。收到请求后按设置延迟，采样光标位置，启动主屏捕获和控件探测。
2. [捕获后端](../crates/oxpin-capture/src/gdi.rs) 用 GDI 读取主屏，生成自上而下的 BGRA 缓冲。覆盖层使用这份冻结帧，绘制选框、控件和标注，无全屏暗色蒙层。
3. [探测线程](../crates/oxpin-system/src/uia.rs) 合并窗口、子窗口和 UI Automation 的几何边界。按会话和窗口缓存结果，对延迟提供信息的应用补查一次。必要时尝试 MSAA。光标请求队列只保留最新位置。
4. [选区](../crates/oxpin-ui/src/overlay/selection.rs) 以逻辑像素绘制。导出时用窗口缩放比例映射到物理像素，裁剪到冻结帧边界。滚轮在包含当前控件的各层矩形间切换。
5. [导出线程](../crates/oxpin/src/controller.rs) 转换选区的颜色通道，通过 [标注引擎](../crates/oxpin-annotate/src/lib.rs) 合成 RGBA 图片。复制只写剪贴板。保存会独占创建 PNG，文件重名时递增后缀，再写入本地历史。

## 识字走独立路径

[识字面板](../crates/oxpin-ui/src/overlay/ocr.rs) 从冻结帧裁剪原始选区，绕过标注合成。[OCR 模块](../crates/oxpin-ocr/src/lib.rs) 对副本进行灰度转换，按需反相或放大，然后调用 Windows.Media.Ocr。识别失败时保留选区。取消面板会丢弃迟到的回调，避免覆盖剪贴板。

## 模块边界

| Crate | 负责的内容 |
| --- | --- |
| `oxpin` | 启动、消息路由、捕获调度、剪贴板和 PNG 导出 |
| `oxpin-ui` | GPUI Kit 1.2.0 设置页、主题、冻结层、工具栏和识字面板 |
| `oxpin-system` | Win32 窗口定位、热键、托盘、控件探测和开机自启 |
| `oxpin-capture` | 主屏取图、像素格式和裁剪 |
| `oxpin-annotate` | 标注模型、几何和栅格合成 |
| `oxpin-ocr` | 系统识别引擎、图像预处理和中英文间距 |
| `oxpin-config` | 配置默认值、JSON 持久化和文件名模板 |
| `oxpin-storage` | SQLite 保存历史 |

参见[测试与性能测量](TESTING.md)和[本地数据与隐私](../PRIVACY.md)。
