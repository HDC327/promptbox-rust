# AI 提示词工具箱

一个用 Rust 和 Windows 原生 API 写的小工具。常驻任务栏边缘，鼠标一放上去就显示提示词，不占用全局快捷键，点击即复制。适合 Codex、Claude Code、Cursor、Trae 等需要反复输入协作提示词的场景。

[下载 Windows 绿色版](https://github.com/HDC327/promptbox-rust/releases/latest)

![任务栏胶囊](assets/capsule.png)

![界面预览](assets/preview.png)

## 使用方法

1. 下载 Release 中的 Windows x64 ZIP，解压到有写入权限的文件夹。
2. 双击 `PromptBoxRust.exe`。无需安装 Rust、Node.js 或 .NET。
3. 鼠标经过胶囊后展开悬浮窗，经过底部「开始前」「进行时」「完成后」直接切换。
4. 点击提示词即可复制完整文本；鼠标移出后约 350 毫秒自动收起。
5. 长按胶囊左右拖动，可调整位置。位置会被保存；右键胶囊可以退出。

程序不会主动添加开机启动项。如需开机常驻，可自行把程序快捷方式放到 Windows 的 Startup（运行 `shell:startup`）文件夹。

## 词库与 Git 同步

安装包内附 `PROMPTS.md`，即使离线也能使用。词库是普通 Markdown，分三个阶段，提示词正文保留原文并支持多行。

- 默认同步本公开仓库 main 分支的 `PROMPTS.md`。
- 同步需要安装 [GitHub CLI](https://cli.github.com/) 并完成授权；私有仓需有该仓库的读取权限。没有 GitHub CLI 也可使用本地缓存。
- 使用自己的词库时，在 EXE 同目录创建 UTF-8 文本文件 `source.txt`，内容仅一行 `owner/repository`，对应仓库 main 分支的 `PROMPTS.md`。无需在文件里填写令牌或密码。
- 在 GitHub 修改词库，再点悬浮窗右上角「同步」。工具只拉取文件，不上传、不提交、不修改 GitHub 仓库。失败保留上次可用缓存。

词库格式：

```markdown
## 开始前

### [p01] 提示词标题
<!-- prompt -->
提示词正文，可包含多行。
<!-- /prompt -->

## 进行时

## 完成后
```

请给每条提示词唯一的 ID，并完整保留正文起止标记。

## 设计

- Rust + Win32/GDI 原生窗口，无 WebView、无 Node 运行时。
- 内置多尺寸 H 应用图标，支持 Windows 文件资源管理器及快捷方式。
- 深色悬浮面板、圆角抗锯齿、中文标点避头尾、两行预览。
- 区分全屏与置顶截图遮罩，避免操作其他窗口时主动隐藏胶囊。
- 只读 Git 拉取，缓存原子替换；不读取其他仓库文件、聊天记录或凭据明文。
- 本机文件 `source.txt`、`capsule-x.txt`、`promptbox.log` 均保存在 EXE 同目录，不随公开源码提交。

## 从源码构建

已在 Windows 11 x64 真机测试。需要 Rust MSVC 工具链和 Windows SDK（资源编译器 rc.exe，用于嵌入应用图标）。

```powershell
cargo test --locked
cargo build --release --locked
```

生成 `target/release/promptbox_rust.exe`。将其与 `PROMPTS.md` 放在同一个可写目录即可运行。

可选诊断版本（用于开发，非发行版）：

```powershell
cargo build --release --locked --features diagnostics
```

诊断版放到词库同目录后运行 `--self-test`，会执行只读 Git 验证和渲染预览，不修改远端。普通发行版不含 PNG 导出依赖。