# 本地数据与隐私 · Privacy

OxPin 在用户触发截图或识字后读取主显示器。冻结帧包含整个主屏，包括选区外可能出现的内容。控件吸附只使用窗口和控件的几何信息。文字识别使用本机 Windows OCR，引擎输入为原始选区。标注不会遮盖 OCR 输入中的文字。

OxPin 当前没有账号系统、遥测或截图上传功能。截图和 OCR 无需联网使用。构建时 Cargo 会下载依赖，Windows 可能需要单独安装识别语言包。

| 数据 | 默认位置 | 如何清理 |
| --- | --- | --- |
| PNG 文件 | 系统「图片」目录下的 `OxPin` 或「保存」中指定的文件夹 | 在资源管理器删除需要清理的文件 |
| 设置 | `%APPDATA%\OxPin\config.json` | 退出后删除可恢复默认配置 |
| 保存历史 | `%LOCALAPPDATA%\OxPin\oxpin.db` | 退出后删除数据库及同名 `-wal`、`-shm` 文件 |
| 图片及识别文字 | Windows 剪贴板 | 在 Windows 中清空剪贴板及剪贴板历史 |

- 保存历史包含文件路径、时间、尺寸和来源。删除图片不会同步清除历史。仅复制图片或识字不会新增 PNG 或历史记录。
- 未指定保存目录且无法定位「图片」时，程序会使用系统临时目录。无法定位配置目录时，配置写入当前工作目录的 `OxPin-config.json`。
- 开机自启默认关闭。已启用时，卸载前在「设置 → 系统」关闭，移除当前用户的启动项。
- 系统剪贴板历史、跨设备同步、云盘和备份软件可能保留其他副本。分享截图前检查通知、文件名、账号和背景内容。荧光笔有透明度，避免用它遮盖敏感信息。
- 诊断计时需显式启用。终端输出可能包含本机路径。报告问题前请检查附件和日志，优先使用合成示例。

## English

Capture reads the entire primary display on request. Control detection uses geometry. Windows OCR processes the original selection locally, including text underneath annotations. OxPin has no account, telemetry or screenshot upload feature.

Only saving a PNG creates a history entry with path, time, dimensions and source. Copying uses the Windows clipboard. The OS and sync tools may keep other copies. To remove local data, disable automatic startup, quit OxPin, remove the files listed above and clear clipboard history. Check your chosen output directory and backups. If Pictures is unavailable, saving can fall back to the system temporary folder.
