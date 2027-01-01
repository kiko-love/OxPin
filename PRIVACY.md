# 本地数据与隐私 · Privacy

OxPin 在用户触发截图或识字后读取虚拟桌面。冻结帧可能包含多个显示器和选区外的内容。Wayland 使用桌面授权的图像或 Sway 焦点输出，系统门户可能在「图片」目录留下整屏文件。OxPin 不会删除系统生成的文件。控件吸附使用边界、控件类型、可见性和所属进程，不读取控件文字。文字识别在本机使用 PP-OCRv5、Windows OCR、macOS Vision 或 Linux Tesseract，截图识字前会应用「纯色遮盖」，取色和导出也遵循这层遮盖。马赛克、模糊、涂画下的文字仍可能被识别。贴图上的识字使用已合成的图像。

在截图之外主动触发剪贴板贴图（`F3`、托盘或设置按钮）时，程序会尝试读取图片或文字。贴图在内存中保留选区图片，隐藏不会释放，关闭或退出后移除。普通贴图会保留裁剪后的底图和可编辑标注。包含纯色遮盖、模糊或马赛克时只保留合成结果。默认不会自动保存贴图。

启动长截图后会持续读取选区，直到暂停或关闭。自动滚动向锁定的目标发送滚轮消息。请避免其他窗口、通知或悬浮层遮住选区。条码识别使用本地像素，不会访问识别出的链接。启用按应用暂停热键时，会在本机查询前台进程的可执行文件名，匹配规则保存在配置中。导出预览仅接收合成后的图像，直接导出的文件不会创建截图历史记录。

OxPin 没有账号系统或遥测。AI 功能可选。每次确认发送后才会联系所选服务，连接测试也会发送短提示词。请求可能包含识别文字、术语、对话历史、表格、已选的整张选区图及用户手动添加的剪贴板图片。框选文字只限制文字输入，发送原图时仍包含整张选区。请先检查发送预览。停止请求无法收回已发送的数据。

模型地址、动作和术语以明文保存在配置目录的 `ai.json`。只在专用密钥栏输入密钥。密钥保存在 Windows 凭据管理器、macOS 钥匙串或 Linux Secret Service，可在模型设置中移除。分享动作前请检查提示词。仅限本机模式只允许回环地址，本机代理仍可能把数据转交其他服务。服务的数据保留、费用由提供商决定。遮盖建议可能遗漏，请检查并使用遮盖后的独立副本。

截图和 OCR 无需联网使用。构建时 Cargo 会下载依赖。默认便携打包脚本从 PaddlePaddle 在 Hugging Face 上的仓库下载并校验模型和字典。应用本身不下载模型，Windows OCR 可能需要单独安装识别语言包。

| 数据 | 默认位置 | 如何清理 |
| --- | --- | --- |
| PNG 文件 | 系统「图片」目录下的 `OxPin` 或「保存」中指定的文件夹 | 用文件管理器删除需要清理的文件 |
| Windows 设置 | `%APPDATA%\OxPin\config.json` | 退出后删除可恢复默认配置 |
| Windows 保存历史 | `%LOCALAPPDATA%\OxPin\oxpin.db` | 退出后删除数据库及同名 `-wal`、`-shm` 文件 |
| macOS 配置与历史 | `~/Library/Application Support/OxPin/` | 退出后删除对应配置或历史文件 |
| Linux 配置与历史 | 默认在 `~/.config/OxPin/` 与 `~/.local/share/OxPin/`，遵循 XDG 配置 | 退出后删除对应配置或历史文件 |
| 图片及识别文字 | 系统剪贴板 | 清空剪贴板及剪贴板历史 |

- 保存历史包含文件路径、时间、尺寸和来源。删除图片不会同步清除历史。仅复制图片或识字不会新增 PNG 或历史记录。
- 未指定保存目录且无法定位「图片」时，程序会使用系统临时目录。无法定位配置目录时，配置写入当前工作目录的 `OxPin-config.json`。
- 开机自启默认关闭。已启用时，卸载前在「设置 → 系统」关闭，移除当前用户的启动项。
- 系统剪贴板历史、跨设备同步、云盘和备份软件可能保留其他副本。分享截图前检查通知、文件名、账号和背景内容。荧光笔有透明度，避免用它遮盖敏感信息。
- 诊断计时需显式启用。终端输出可能包含本机路径。报告问题前请检查附件和日志，优先使用合成示例。

## English

Capture can include multiple displays and content outside your selection. On Wayland, the desktop portal may save the entire authorized screenshot in Pictures. OxPin leaves that file in place. Control detection checks geometry, visibility, type and process ownership without reading control text. The packaging script downloads and verifies the model. Recognition uses PP-OCRv5, Windows OCR, Vision or Tesseract locally. Local OCR honors solid redactions during capture. Blur and mosaic leave the underlying text accessible. A clipboard pin command reads an image or text from the system clipboard. Pins retain cropped images in memory even when hidden, until closed. Pins can retain editable layers unless they include solid redaction, blur or mosaic. Scrolling capture reads the selected area until paused or closed. Automatic scrolling sends wheel messages to its target. Barcode decoding is local. Shortcut rules query the foreground executable name and are stored in the user configuration. OxPin has no account or telemetry. Optional AI requests require confirmation, including connection tests. Check the endpoint, conversation, OCR text, glossary, table and image attachments before sending. An attached selection includes its full cropped image. Verify redacted copies manually. Local endpoints may forward data. Cancelling cannot recall transmitted data. Models, glossary and actions are stored in ai.json under the app configuration directory. Use the dedicated key field and remove keys through model settings or the system store (Windows Credential Manager, macOS Keychain or Linux Secret Service).

On macOS the configuration and history live in `~/Library/Application Support/OxPin/`. Linux uses the `OxPin` subdirectories in the XDG configuration and data directories, typically `~/.config` and `~/.local/share`.

Only the standard PNG save action creates a history entry with path, time, dimensions and source. Copying uses the system clipboard. The OS and sync tools may keep other copies. To remove local data, disable automatic startup, quit OxPin, remove the files listed above and clear clipboard history. Check your chosen output directory and backups. If Pictures is unavailable, saving can fall back to the system temporary folder.
