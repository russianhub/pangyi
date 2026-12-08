# 旁译品牌图标

`icon-source.png` 是用户提供的 1254×1254 原始附件，按字节留档。用于生产的唯一图形源是 `icon.svg`。圆角外侧保留透明。三种色块使用原图对应区域中心 51×51 px 的众数。

| 色块 | 取样中心 (x, y) | SVG 常量 |
| --- | --- | --- |
| 暖米色 | (100, 600) | `#FCE9D8` |
| 深棕黑 | (600, 440) | `#2B211F` |
| 赭橙 | (830, 800) | `#CE5B2D` |

## 导出

使用 Inkscape 1.4、Pillow 13 和 Noto Sans CJK Bold TTC，从仓库根目录运行：

```bash
python tools/export_brand_icons.py
```

可用 `--font` 指定 Noto Sans CJK Bold 的 TTC 路径。每个尺寸由 Inkscape 独立渲染。ICO 使用 16、20、24、32、48、64、128 和 256 px 的帧，256 px 帧采用 PNG 压缩。单色图标用两块形状的描边，适合浅色任务栏的深色版和深色任务栏的白色版。

| 位置 | 使用的资源 |
| --- | --- |
| 安装器、桌面 EXE、副本卸载入口、更新器 | Windows 图标组资源 1，取合适的 ICO 帧 |
| 应用和功能中的卸载图标、TSF 语言配置 | 安装目录的 `pangyi.ico`，图标索引 0 |
| 32/64 位输入法 DLL | Windows 图标组资源 1 |
| 开始菜单 | 快捷方式指向设置 EXE，取其图标组资源 1 |
| 设置窗口 | Slint 侧栏使用 SVG，窗口图标使用 128 px PNG，EXE 嵌入 ICO |
| 独立伴随程序托盘 | Windows 图标组资源 2/3，按系统任务栏主题和图标指标选择。正式安装包未包含伴随程序 |
| README 和 GitHub 社交预览 | 128 px PNG、1280×640 PNG |
| 网站 favicon | 仓库暂无网站入口 |

安装结束会向 Windows 外壳发出针对各图标路径的更新通知。TSF 刷新仍遵循安装器现有的注销提示。社交预览是 GitHub 仓库级设置，待确认后可在仓库设置上传 `social-preview.png`。

[ICO 尺寸与托盘预览](size-preview.png) · [社交预览](social-preview.png)
