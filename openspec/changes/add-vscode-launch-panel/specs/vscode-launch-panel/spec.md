# Spec Delta

## Purpose

让用户在 DiffCode 中选中一个本地仓库后，查看仓库已有的 VS Code 终端启动配置，并通过内置终端运行开发、构建和其他项目命令。配置继续由仓库文件维护，终端输出集中在 DiffCode 窗口中。

## ADDED Requirements

### Requirement: 查看当前仓库的运行配置

Windows 版 DiffCode SHALL 提供侧栏「运行」入口和可收起的面板。面板 SHALL 读取当前本机仓库根目录下的 `.vscode/launch.json`，支持 JSONC 注释和尾逗号，按 `configurations` 中的顺序显示条目。打开面板、切换仓库或刷新列表 SHALL 只读取配置。选中仓库分组或未选择仓库时，面板 SHALL 提示选择一个仓库。

#### Scenario: 打开 TimeGenie 的运行面板

- **WHEN** 用户选中 TimeGenie 并打开「运行」面板
- **THEN** 列表依次显示 `codex`、`dev`、`build` 和 `release`，每个可执行行都有运行按钮
- **AND** 四条命令均等待用户点击运行

#### Scenario: 切换仓库或刷新配置

- **WHEN** 面板打开期间用户切换仓库，或者编辑配置文件后点击刷新
- **THEN** 面板显示当前仓库最新读取的配置，先前仓库的条目无法再从面板触发

#### Scenario: 仓库没有可读取的运行列表

- **WHEN** 配置文件缺失、`configurations` 为空、文件不可读取或内容解析失败
- **THEN** 面板显示与情况对应的提示，用户可以刷新重试

### Requirement: 识别终端命令与工作目录

可执行条目 SHALL 使用 `type: node-terminal` 和 `request: launch`，并包含非空的 `name` 与 `command`。缺省的 `cwd` SHALL 使用仓库根目录。绝对工作目录、相对于仓库根目录的路径和 `${workspaceFolder}` 展开后的路径 SHALL 可作为工作目录。命令中出现的 `${workspaceFolder}` 同样 SHALL 展开。工作目录无效、条目类型不兼容，或条目依赖首版无法处理的 VS Code 字段时，面板 SHALL 保留能识别出名称的条目，并显示无法运行的原因。其他有效条目仍可执行。

#### Scenario: 在仓库子目录运行

- **WHEN** 用户运行 `cwd` 为 `${workspaceFolder}/src-tauri` 的配置
- **THEN** 终端在当前仓库的 `src-tauri` 目录执行命令，包括仓库路径含空格或中文的情况

#### Scenario: 有效配置和依赖调试器的配置并存

- **WHEN** 文件同时包含终端命令、`attach` 配置或依赖 `preLaunchTask` 的配置
- **THEN** 终端命令可运行，其他条目显示对应原因

#### Scenario: 工作目录不可用

- **WHEN** 配置指定的 `cwd` 解析后不存在、不是目录或仍包含当前不支持的 VS Code 变量
- **THEN** DiffCode 提示工作目录问题，且保留现有终端和工作目录

### Requirement: 在内置终端执行选中的配置

点击某条可执行配置的运行按钮后，DiffCode SHALL 只启动该配置的命令，显示内置终端并切换到以配置名命名的终端标签。命令退出后 SHALL 保留可查看的输出。再次运行同一仓库的同一配置时，已结束的脚本终端 SHALL 可复用，忙碌的终端 SHALL 继续工作并为本次运行开新标签。

#### Scenario: 从项目根目录启动开发命令

- **WHEN** 用户点击 TimeGenie 的 `dev` 运行按钮
- **THEN** DiffCode 切到 `dev` 终端标签，并在 TimeGenie 根目录执行 `npm run tauri:dev`

#### Scenario: 再次执行同一配置

- **WHEN** 用户再次点击同一配置的运行按钮
- **THEN** 上次的终端空闲时在同一标签重新运行，终端忙碌时为本次运行开启新标签
