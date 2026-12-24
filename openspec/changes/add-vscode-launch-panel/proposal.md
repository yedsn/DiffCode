# Proposal

## Why

TimeGenie 等项目已在 `.vscode/launch.json` 中维护开发、构建和发布命令。DiffCode 可以直接读取这些配置，让用户切到仓库后一次点击就能在内置终端执行。

## What Changes

- 在 Windows 版侧栏增加可收起的「运行」面板，跟随当前仓库，按文件顺序显示运行配置。
- 读取 VS Code 的 JSONC 配置，支持 `node-terminal` 启动项的 `name`、`command` 和可选的 `cwd`。缺省工作目录为当前仓库根目录，支持 `${workspaceFolder}` 和仓库下的相对目录。
- 点击配置的运行按钮后，在 DiffCode 内置终端执行，终端标签使用配置名。再次运行时沿用现有项目脚本的终端复用规则。
- 配置缺失、解析失败或条目类型不受支持时，在面板中显示原因。

## Capabilities

### New Capabilities

- `vscode-launch-panel`。发现、显示和执行当前仓库的 VS Code 终端启动配置。

### Modified Capabilities

## Impact

- 涉及 Windows 版使用的 Rust 项目侧栏、启动配置读取逻辑和内置终端的项目脚本执行入口。
- 运行配置的来源是仓库中的 `.vscode/launch.json`。首版覆盖本机仓库的终端命令。
