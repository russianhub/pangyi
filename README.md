<img src="assets/brand/icon-128.png" alt="旁译图标" width="72" height="72">

# 旁译 Pangyi

敲中文拼音，在 Windows 输入法的候选窗里看俄语释义。

**面向俄语学习者的 Windows 系统输入法。** 输入熟悉的中文拼音，在候选窗里查看对应的俄语释义；有重音的数据会显示重音。写作、聊天、记单词，都从一次输入开始。

**[↓ 下载 v4.23.0 Windows 安装包](https://github.com/russianhub/pangyi/releases/download/v4.23.0/pangyi-v4.23.0.exe)** · [更新说明](docs/releases/v4.23.0.md) · [反馈问题](https://github.com/russianhub/pangyi/issues)

免费开源 · 本机运行 · 无广告 · 输入法本体离线，词书下载在设置程序里

账号是可选功能。输入法核心离线：不登录也能打字、用本机词库和表情包，输入法 DLL 不访问网络。只有从设置打开「旁译账号」并登录时，那个窗口才会联网。

输入法本体（`pangyi_ime.dll`）完全离线，不联网。检查更新由独立的 `pangyi-updater.exe` 完成：自动检查只请求版本信息（`https://eyuxq.com/latest.json`），设置里的「更新」行可以随时关闭。只有你在更新弹窗里选择下载时，这个独立程序才会去取安装包。设置程序可以联网下载词书；只有已经下载到本机的词书能离线使用，输入法 DLL 只读这些本机文件。

## 先试这三个输入

| 你想做什么 | 这样操作 |
| --- | --- |
| 边打中文，边看俄语 | 输入 `pengyou`，在“朋友”旁查看俄语释义 |
| 聊天时快速选表情 | 设置中开启表情模式，回到中文模式输入 `xdm`，候选中出现 🤝 |
| 临时输入英文 | 单独轻按一下 `Shift`，看到中/英模式切换提示后继续输入 |

旁译接入 Windows 输入法系统（TSF），安装后按 `Win + 空格` 切换使用，无需每次启动独立查词程序。可在记事本、Word、浏览器、聊天软件等支持系统输入法的应用中使用；具体兼容情况欢迎反馈。

## v4.23.0：词书书架

设置程序新增「词书」。可以搜索、按分类浏览、下载和移除。下载在设置程序里完成；输入法只读取已经下载到本机的词书，输入法 DLL 不联网。

[查看 v4.23.0 更新说明](docs/releases/v4.23.0.md)

## v4.22.3：修复检查更新

修复更新程序无法通过 HTTPS 检查和下载更新的问题。v4.22.2 用户请下载新版安装包覆盖安装一次。

[查看 v4.22.3 更新说明](docs/releases/v4.22.3.md)

## v4.22.2：任务栏图标与桌宠动画修复

覆盖升级时更新 Windows 任务栏输入指示器的图标注册，改善桌宠在输入第三个字母附近的轮廓重影。

[查看 v4.22.2 更新说明](docs/releases/v4.22.2.md)

## v4.22.0：Windows 乌龟桌宠

在「旁译设置 → 输入 → 桌宠」勾选「显示桌宠」，乌龟会随未上屏的拼音伸缩脖子。可以拖动它，旁译会记住位置。桌宠默认关闭。

[查看 v4.22.0 的完整更新说明](docs/releases/v4.22.0.md)

## v4.21.0：个人词库编辑器

- 在「旁译设置 → 词库」编辑词条、导入主题词典和 TSV、调整候选顺序、备份或撤销。
- 打字时用 ↑ / ↓ 移动高亮，再按 Ctrl+Shift+F2，把当前拼音和候选加入个人词库。快捷键可改，也可关闭。
- 在词库页查看本机常用词，可将常打的词加入个人词库。

[查看 v4.21.0 的完整更新说明](docs/releases/v4.21.0.md)

## v4.20.0：新的设置窗口

- **独立的设置程序**：双击桌面或开始菜单里的「旁译」，打开的是 `pangyi-settings.exe`。左侧有导航，设置按分组卡片排列，开 / 关项用开关，多选项用分段控件，强调色跟着所选配色走。
- **这是第一次把新设置窗口放进安装包**。v4.19.0 里还是旧的一排按钮。从旧版升级后，若仍看到旧界面，请完全退出相关应用并注销后重新登录。
- **还没在真实 Windows 上亲手验证**：新窗口经过 Linux 下的实际运行截图，以及 Windows CI 的编译和单元测试。请不要把它当成已经在 Windows 真机上用过。

[查看完整更新、安装说明与尚未在 Windows 上手工验证的部分 →](docs/releases/v4.20.0.md)

## v4.18.0：可以加自己的词，也可以打出表情和符号

- **用户词库**：在 `%LOCALAPPDATA%\Pangyi\user-dict.tsv` 里加词，在 `user-gloss.tsv` 里改已有词的俄语。不用联网，也不用账号。第一次切到旁译时，如果文件还不存在，会生成带说明的模板。
- **表情包和符号包**：把 `*.tsv` 放进 `%LOCALAPPDATA%\Pangyi\packs\`，下一次打这个拼音就生效，删掉文件就关闭。官方包用仓库里的 `scripts/pangyi-packs.ps1` 下载，并核对 SHA256。输入法本身不访问网络。
- **还没在真实 Windows 上亲手验证**：这两项目前只经过单元测试和持续集成。请不要把它们当成已经稳定的功能。

[查看完整更新、重启说明与尚未在 Windows 上手工验证的部分 →](docs/releases/v4.18.0.md)

## 三步开始

1. 下载并运行上方 `pangyi-v4.23.0.exe` 安装包。该版本未签名；若出现 SmartScreen 提示，先确认下载来源与 [Release 中的 SHA256](https://github.com/russianhub/pangyi/releases/tag/v4.23.0)，再决定是否继续运行。
2. 首次安装后，按安装提示注销并重新登录（也可重启电脑）；升级后，保存工作并完全退出、重新打开使用旁译的应用，让它加载新版输入法。
3. 按 `Win + 空格` 选择「旁译」，输入 `pengyou` 或 `kaifa` 开始使用。双击桌面「旁译」打开设置。

> **什么时候需要重启？** 安装或升级涉及输入法组件加载。如果升级后仍像旧版，先完全退出应用（含后台进程）再打开；仍无效时注销后重新登录。切换英文或表情模式、调整一键加词快捷键以及编辑个人词库可以在日常使用中生效。

## 常用操作

| 操作 | 用法 |
| --- | --- |
| 切换到旁译 | `Win + 空格` |
| 全拼 / 缩写 | `nv` → 女，`lvxing` → 旅行；支持首字母缩写，如 `gz` → 工作 |
| 选择候选 | `↑` / `↓` 移动，空格确认当前候选 |
| 翻页 | `-` / `=` 或 `PageUp` / `PageDown`；上下移动到页边界时可跨页 |
| 修改拼音中间的错字 | `←` / `→` 移动插入位置；`Home` / `End` 到两端；退格 / Delete 删除 |
| 选择俄语义项（竖排） | 拼音光标在最右时再按 `→` 进入俄语侧，继续 `→` 切换义项，`←` 返回中文侧；空格确认 |
| 中英切换 / 大写 | 单独轻按 `Shift` 切中英；`Caps Lock` 控制大写 |
| 使用表情 | 设置 →「表情模式」开；在中文模式输入完整关键词，选择表情候选后确认 |
| 调整界面 | 双击桌面「旁译」，设置候选个数、字号、横竖排、主题等 |

表情模式关闭后不注入表情候选；表情不会进入自学习词库。表情是 Unicode 字符和颜文字，显示效果受 Windows 字体影响，不是图片贴纸。

## 本地词库与数据来源

- 当前中文词典 **457,138 条记录**；其中有俄语译文的条目显示释义，并非每个中文词都已有俄语译文。
- 数据来自 CC-CEDICT、俄语维基词典（含 kaikki 英文维基枢轴）、Wikdict、FreeDict、UniHan、jieba 等免费来源，未使用付费翻译 API。高频词里已经核对过的错译，用 [`data/gloss-overrides.tsv`](data/gloss-overrides.tsv) 在加载时整条换掉俄语；这份表是原创，随数据按 CC BY-SA 分发，不替代下面的上游署名。
- 词典释义适合辅助查词与学习；多义词需结合语境判断。
- 数据文件怎样生成，见 [数据流水线](docs/data-pipeline.md)。常用词俄语释义的覆盖率和抽查，见 [释义抽查](docs/gloss-audit.md)。
- 数据署名与分发要求见 [NOTICE.md](NOTICE.md)。

灵感来自 [青简 Qingjian](https://qingjian.app)，旁译专注中文 → 俄语。

## 自己的词和俄语

安装包里的词库不能直接改。要加自己的词，或者换掉某个词的俄语，在本机这两个文本文件里写，不用联网，也不用账号：

- `%LOCALAPPDATA%\Pangyi\user-dict.tsv` — 添加词（词头、拼音、可选俄语、可选权重）
- `%LOCALAPPDATA%\Pangyi\user-gloss.tsv` — 改已有词的俄语

这两个文件和自定义短语、自学习记在同一个文件夹。第一次切到旁译时，如果文件还不存在，会生成带说明的模板。它们只留在你的电脑上，不会上传，也不属于下面 CC BY-SA 词典数据。格式、权重怎么排、以及怎么打开文件夹，见 [用户词库](docs/user-dictionary.md)。

## 表情包和符号包

常用表情、颜文字、标点、数学符号，以及 «»、№、₽ 这类俄语符号，可以做成一份「包」放在本机：

```text
%LOCALAPPDATA%\Pangyi\packs\
```

放进这个文件夹的 `*.tsv` 会在下一次打拼音时生效，删掉文件就关闭。官方包用仓库里的 `scripts/pangyi-packs.ps1` 下载，并核对 SHA256。

输入法只读已经在本机的文件。查词和打字都在你的电脑上完成。下载是另一个脚本做的事；不运行这个脚本，输入法就不会去访问网络。输入法 DLL 里没有下载代码，也不会在你打字时自己去取表情包。账号登录同样不在 DLL 里：只有你从设置打开账号窗口并登录时，那个窗口才联网，而且不上传词库或按键。

怎么下载、怎么写一个包给别人，见 [表情包](docs/emoji-packs.md)。

## 词书

设置里的「词书」列出可以下载的俄语词书。下载由设置程序完成，不在输入法 DLL 里。下载并启用之后，候选窗优先显示这本书里的俄语释义；你在用户词库里自己写的俄语仍然优先。词书按学习阶段和场景整理，例如俄语入门、基础会话、日常生活、社会与文化，以及基础 A1 / A2 / B1、交通、购物、租房、留学办事、等级考试、数字与时间。这些词书不是《走遍俄罗斯》或别的教材的词表。

词书正文不编进输入法 DLL。设置里点下载后，程序在内部用 HTTP 取回文件，写到 `%LOCALAPPDATA%\Pangyi\wordbooks\`，已启用的 id 写在旁边的 `wordbooks-enabled.txt`。输入法只读这些本机文件。还没下载的词书不会进候选窗。下载根地址在 `wordbooks/download.txt`，指向本仓库 main 上的词书文件，合并进 main 之后才能下到。以后若改到 `download.eyuxq.com`，只改那一行。格式见 [wordbooks/README.md](wordbooks/README.md)。

和具体教材同名的词表（例如大学俄语东方、人教版）还没有做，需要授权后才能整理。

## 反馈与卸载

欢迎在 [Issues](https://github.com/russianhub/pangyi/issues) 用中文反馈。请附 Windows 版本、旁译版本、应用名称、复现步骤；截图前请遮住私人信息。

卸载可运行 `"C:\Program Files\Pangyi\pangyi.exe" --uninstall`，完成后按提示注销或重启。

## 可选账号

设置中的「旁译账号」打开单独的账号窗口，用邮箱验证码登录，不设置密码。没有配置身份服务时，窗口会写明登录不可用，不会显示登录成功。

登录状态用 Windows DPAPI 加密后保存在 `%LOCALAPPDATA%\Pangyi\account.dat`。退出登录会删掉它。词库和按键不会上传。配置方法、隐私说明和 Windows 手工验收见 [邮箱验证码登录](docs/email-login.md)。

## 从源码构建

Windows + Rust（[rustup](https://rustup.rs)）：

```powershell
cd ime
cargo build --release                    # 64 位 pangyi_ime.dll（cdylib）
# 32 位 DLL：需要 tools/llvm-mingw，并把 build/x86-stub.c 编成 build/x86-stub.o
# 再链进 i686-pc-windows-gnu（做法与 CI 相同，见下一节）
# 安装包 exe：先编更新程序和设置程序，连同两个 DLL 放进 ime/payload/，再编 setup
cargo build --release --manifest-path updater/Cargo.toml    # updater/target/release/pangyi-updater.exe
cargo build --release --manifest-path settings/Cargo.toml   # settings/target/release/pangyi-settings.exe
cargo build --release --bin setup                          # ime/target/release/setup.exe
```

`setup.exe` 用 `include_bytes!` 把 `ime/payload/pangyi-settings.exe` 嵌进去，安装时写到 `C:\Program Files\Pangyi\pangyi-settings.exe`。所以要先编出设置程序，再编安装包。

词库 `ime/src/dict.tsv` 以 `include_str!` 直接编进二进制，没有任何运行时数据文件依赖。`ime/payload/`（DLL、更新程序和设置程序）在 `.gitignore` 里，需要在打安装包之前自己放进去。品牌图标由构建直接读取 `assets/brand/pangyi.ico`，修改和导出方法见[品牌素材说明](assets/brand/README.md)。

## 持续集成与发布

[![持续集成](https://github.com/russianhub/pangyi/actions/workflows/ci.yml/badge.svg)](https://github.com/russianhub/pangyi/actions/workflows/ci.yml)

`.github/workflows/ci.yml` 在推送到 `main`，以及指向 `main` 的拉取请求上运行，使用 `windows-latest`。设置程序入口这一支在合入 main 之前，push 到 `cursor/settings-entry-switch-fc06` 也会跑同一套构建。

- 64 位：`cargo build --release --lib`。运行器默认是 MSVC 工具链，和本机 rustup 默认宿主上的 `cargo build --release` 一致，产物是 `pangyi_ime.dll`。
- 32 位：下载 [llvm-mingw 20261020](https://github.com/mstorsjo/llvm-mingw/releases/tag/20261020) 的 msvcrt、x86_64 压缩包，核对 SHA256 后解到 `tools/llvm-mingw`（该目录已 gitignore）。用其中的 `i686-w64-mingw32-gcc` 把 `ime/build/x86-stub.c` 编成 `x86-stub.o`，再以 `i686-pc-windows-gnu`、`-C link-self-contained=no`、`+crt-static` 链出 32 位 DLL。
- `cargo test --locked`（`ime` 这个包，含各个 bin 的编译），以及 `cargo test --locked --manifest-path updater/Cargo.toml`。`dict.tsv`、`lm.tsv` 直接在 Git 里，不是 Git LFS；checkout 用默认设置即可。
- 两个 DLL 从品牌目录嵌入图标，再复制到 `ime/payload/`。64 位 `pangyi-settings.exe` 先编出来，复制进 `ime/payload/`，再 `cargo build --release --bin setup`。CI 会在日志里打印 `pangyi-settings.exe` 和 `setup.exe` 的字节数。这一步只在 CI 里验证，不上传文件。

32 位链接在工具链目录里补两样东西，不改仓库里的源文件，也不提交生成的对象：

- `x86-stub.o` 提供 `__register_frame_info` 这一组空实现。`i686-pc-windows-gnu` 的 `rsbegin.o` / `rsend.o` 会引用它们，llvm-mingw 的 libunwind 没有这些符号。
- rustc 还会传 `-lgcc`、`-lgcc_eh`。llvm-mingw 没有这两个文件名，脚本把一个占位对象做成 `libgcc.a`，并把静态 `libunwind.a` 复制为 `libgcc_eh.a`。帧注册符号仍然来自 stub。`+crt-static` 用来把 unwind 静态链进去，安装包不依赖 `libunwind.dll`。

Windows 构建用 windres 编译图标资源。CI 会检查两种 DLL、设置程序、更新程序和安装器的内嵌图标。生成的 DLL 和安装包留在构建目录。

Cargo 注册表和 `ime/target` 走 Actions 缓存；llvm-mingw 另有一份缓存。

`.github/workflows/release.yml` 在推送 `v*` 标签（例如 `v4.18.0`）时跑同一套构建，把安装包命名为 `pangyi-<标签>.exe`，并写一个 `sha256sum -c` 能用的 `.sha256` 文件。然后用 `gh release create --draft` 把这两个文件上传到该标签的草稿 Release。说明正文用 `docs/releases/<标签>.md`（`v4.18.0` 就是 `docs/releases/v4.18.0.md`）；没有这个文件，工作流失败，不创建 Release。草稿要人在 GitHub 上核对校验值后再公开。这个标签如果已经有 Release（含草稿），工作流会失败并留下原来的附件。用的是 Actions 自带的 `GITHUB_TOKEN`，不用另配 secret。权限是 `contents: write`（创建 Release）和 `actions: write`（写缓存）。版本号不写在工作流里：安装包里的版本来自 `ime/Cargo.toml`。release workflow 会把
`updater/Cargo.toml` 和 `updater/Cargo.lock` 里 `pangyi-updater` 的版本号，以及 `settings/Cargo.toml` 和 `settings/Cargo.lock` 里 `pangyi-settings` 的版本号，同步成标签后再构建。已经存在的标签和 Release 不会被改写。

把草稿 Release 点「发布」后，网站仓库（russianhub/opensource-sites）的
`pangyi-manifest` 同步工作流（每小时，或手动触发）会下载安装包、计算 SHA256 并用
ed25519 签名，把 `latest.json` 放进网站发布目录并重新部署。清单的主下载地址约定为
Cloudflare R2 直链 `https://download.eyuxq.com/pangyi-v<版本>.exe`（`url`），
GitHub Release 直链写在 `mirrors` 里兜底；安装包不进网站仓库。eyuxq.com 上的下载按钮
读这份清单，已安装用户下次登录会收到更新提醒。输入法 DLL 不参与这次请求。
网站仓库要配的 Secrets，以及工作流还没改到 R2 时的现状，见 [updater/README.md](updater/README.md)。

## 许可

- 代码：MIT（见 [LICENSE](LICENSE)）。`pangyi-settings.exe` 的源码同样是 MIT。
- 设置程序链接的 Slint 按免版税协议 LicenseRef-Slint-Royalty-free-2.0 使用。Slint 1.19 的许可证是 GPLv3、免版税协议、商业许可三选一，本仓库选免版税这一条。关于页放有 “Made with Slint” 署名。输入法 DLL 按 MIT 分发。安装时设置程序写到 `C:\Program Files\Pangyi\pangyi-settings.exe`。
- 数据：CC BY-SA 系列 —— 分发时必须保留 [NOTICE.md](NOTICE.md) 并以相同方式共享。生成步骤见 [数据流水线](docs/data-pipeline.md)，常用词释义抽查见 [释义抽查](docs/gloss-audit.md)。手写覆盖表 `data/gloss-overrides.tsv` 是原创，同样按 CC BY-SA 随数据分发
- 用户自己写的 `user-dict.tsv` / `user-gloss.tsv` 只在用户电脑上，不随安装包分发，也不纳入上面的 CC BY-SA 数据
