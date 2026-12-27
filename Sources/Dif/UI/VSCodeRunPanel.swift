import SwiftUI

struct VSCodeRunPanel: View {
    var project: Project?
    @Environment(AppStore.self) private var store
    @State private var revision = 0
    @State private var loaded: Load?

    private struct Request: Equatable {
        let project: UUID?
        let revision: Int
        let available: Bool
    }

    private struct Load {
        let request: Request
        let rows: Result<[VSCodeLaunch.Configuration], Error>
    }

    var body: some View {
        let available = project.map { store.canRunScripts(in: $0) } ?? false
        let request = Request(project: project?.id, revision: revision, available: available)
        VStack(spacing: 0) {
            HStack {
                SectionLabel(text: L("Run", "运行"))
                Spacer()
                IconButton(symbol: "arrow.clockwise", help: L("Reload launch.json", "刷新 launch.json"),
                           size: 11, isEnabled: available) { revision += 1 }
            }
            .padding(.leading, 16)
            .padding(.trailing, 8)
            .frame(height: UI.s(32))

            if !available {
                notice(L("Select a repository with terminal access", "请选择可打开终端的仓库"))
            } else if let loaded, loaded.request == request {
                switch loaded.rows {
                case .failure(let error): notice(error.localizedDescription)
                case .success(let rows) where rows.isEmpty: notice(L("No launch configurations", "没有运行配置"))
                case .success(let rows):
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 2) {
                            ForEach(rows) { row in configuration(row) }
                        }
                        .padding(.horizontal, 8)
                    }
                }
            } else {
                ProgressView().controlSize(.small).frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .task(id: request) {
            guard let project, available else { return }
            let rows: Result<[VSCodeLaunch.Configuration], Error>
            do { rows = .success(try await VSCodeLaunch.read(in: project.url)) }
            catch { rows = .failure(error) }
            guard !Task.isCancelled else { return }
            loaded = Load(request: request, rows: rows)
        }
    }

    private func notice(_ message: String) -> some View {
        Text(message)
            .font(.ui(size: 12))
            .foregroundStyle(Color.difText2)
            .multilineTextAlignment(.center)
            .padding(.horizontal, 10)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private func configuration(_ row: VSCodeLaunch.Configuration) -> some View {
        let line = try? row.command.get().line
        let detail = line ?? failureMessage(row)
        return HStack(spacing: 5) {
            IconButton(symbol: line == nil ? "exclamationmark.triangle" : "play.fill", help: detail,
                       size: 11, isEnabled: line != nil) {
                if let project { store.runLaunchConfiguration(row, in: project) }
            }
            VStack(alignment: .leading, spacing: 2) {
                Text(row.name).font(.ui(size: 12)).foregroundStyle(Color.difText)
                Text(detail).font(.ui(size: 11)).foregroundStyle(Color.difText3)
            }
            .lineLimit(1)
            Spacer(minLength: 0)
        }
        .frame(height: UI.s(36))
        .help(detail)
    }

    private func failureMessage(_ row: VSCodeLaunch.Configuration) -> String {
        if case .failure(let error) = row.command { return error.message }
        return ""
    }
}
