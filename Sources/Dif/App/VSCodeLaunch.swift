import Foundation

/// Reads the terminal launch configurations a repository can run without the VS Code debugger.
enum VSCodeLaunch {
    struct Failure: LocalizedError {
        let message: String
        var errorDescription: String? { message }
    }

    struct Command {
        let line: String
        let directory: URL
    }

    struct Configuration: Identifiable {
        let name: String
        let occurrence: Int
        let command: Result<Command, Failure>
        var id: String { "\(occurrence) \(name)" }
    }

    static func read(in root: URL) async throws -> [Configuration] {
        let file = root.appendingPathComponent(".vscode/launch.json")
        guard let data = try await HostFiles.readOrExplain(file) else {
            throw Failure(message: L("No .vscode/launch.json in this repository", "此仓库没有 .vscode/launch.json"))
        }
        let document = try JSONSerialization.jsonObject(with: data, options: [.json5Allowed]) as? [String: Any]
        guard let configurations = document?["configurations"] as? [Any] else {
            throw Failure(message: L("launch.json needs a configurations array", "launch.json 需要 configurations 数组"))
        }
        var occurrences: [String: Int] = [:]
        var rows: [Configuration] = []
        for (index, value) in configurations.enumerated() {
            let entry = value as? [String: Any] ?? [:]
            let name = field("name", in: entry) ?? L("Configuration \(index + 1)", "配置 \(index + 1)")
            occurrences[name, default: 0] += 1
            let command: Result<Command, Failure>
            do {
                let parsed = try parse(entry, in: root)
                guard await isDirectory(parsed.directory) else { throw unavailableDirectory(parsed.directory) }
                command = .success(parsed)
            } catch {
                command = .failure(error as? Failure ?? Failure(message: error.localizedDescription))
            }
            rows.append(Configuration(name: name, occurrence: occurrences[name, default: 1], command: command))
        }
        return rows
    }

    private static func field(_ key: String, in entry: [String: Any]) -> String? {
        guard let value = (entry[key] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines), !value.isEmpty else { return nil }
        return value
    }

    private static func parse(_ entry: [String: Any], in root: URL) throws -> Command {
        guard field("name", in: entry) != nil else { throw Failure(message: L("A configuration needs a name", "配置缺少名称")) }
        guard field("type", in: entry) == "node-terminal", field("request", in: entry) == "launch" else {
            throw Failure(message: L("Requires a node-terminal launch configuration", "仅支持 node-terminal 启动配置"))
        }
        let unsupported = ["preLaunchTask", "postDebugTask", "env", "envFile", "windows", "linux", "osx",
                           "runtimeExecutable", "runtimeArgs", "program", "args"]
        if let key = unsupported.first(where: { entry[$0] != nil }) {
            throw Failure(message: L("VS Code field \(key) is unsupported", "暂不支持 VS Code 字段 \(key)"))
        }
        guard let line = field("command", in: entry) else { throw Failure(message: L("A configuration needs a command", "配置缺少命令")) }
        let expanded = try expand(line, workspace: root.remotePath)
        guard entry["cwd"] != nil else { return Command(line: expanded, directory: root) }
        guard let cwd = field("cwd", in: entry) else {
            throw Failure(message: L("The working directory must be a path", "工作目录必须是路径"))
        }
        let path = try expand(cwd, workspace: root.remotePath)
        let directory = path.hasPrefix("/") ? root.sibling(atPath: path) : root.appendingPathComponent(path)
        return Command(line: expanded, directory: directory)
    }

    private static func expand(_ value: String, workspace: String) throws -> String {
        var result = ""
        var remaining = value[...]
        while let start = remaining.range(of: "$" + "{") {
            result += remaining[..<start.lowerBound]
            let rest = remaining[start.upperBound...]
            let end = rest.firstIndex(of: "}") ?? rest.endIndex
            let variable = rest[..<end]
            guard end != rest.endIndex, variable == "workspaceFolder" else {
                throw Failure(message: L("Unsupported VS Code variable \(variable)", "不支持的 VS Code 变量 \(variable)"))
            }
            result += workspace
            remaining = rest[rest.index(after: end)...]
        }
        return result + remaining
    }

    static func isDirectory(_ url: URL) async -> Bool {
        if let target = url.sshTarget {
            return (try? await SSH.run("[ -d \(SSH.quote(url.remotePath)) ]", on: target))?.status == 0
        }
        var directory: ObjCBool = false
        return FileManager.default.fileExists(atPath: url.path, isDirectory: &directory) && directory.boolValue
    }

    static func unavailableDirectory(_ url: URL) -> Failure {
        Failure(message: L("Working directory is unavailable: \(url.displayPath)", "工作目录不可用：\(url.displayPath)"))
    }
}
