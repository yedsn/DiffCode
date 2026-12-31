import SwiftUI

struct GitStatusBar: View {
    @Environment(AppStore.self) private var store

    static var height: CGFloat { UI.s(25) + 1 }

    var body: some View {
        VStack(spacing: 0) {
            Rectangle().fill(Color.difHairline).frame(height: 1)
            HStack(spacing: 4) {
                if let project = store.gitStatusProject {
                    Button {
                        store.showQuickOpen(.checkout)
                    } label: {
                        let label = project.branchLabel
                        let font = NSFont.systemFont(ofSize: UI.s(11), weight: .medium)
                        let width = (label as NSString).size(withAttributes: [.font: font]).width.rounded(.up)
                        HStack(spacing: 5) {
                            Image(systemName: "arrow.triangle.branch")
                            Text(label).lineLimit(1).truncationMode(.middle)
                                .frame(width: min(width + 2, UI.s(180)), alignment: .leading)
                            Image(systemName: "chevron.up").font(.ui(size: 8, weight: .semibold))
                        }
                        .padding(.horizontal, 7)
                        .frame(height: Self.height - 1)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .help(L("Switch branch · \(project.branchLabel)", "切换分支 · \(project.branchLabel)"))
                    syncMenu(project)
                    if let title = operationLabel(project) {
                        Button {
                            store.revealGitOperation(in: project)
                        } label: {
                            Label(title, systemImage: project.status.conflictCount > 0 ? "exclamationmark.triangle" : "arrow.triangle.merge")
                                .lineLimit(1)
                                .padding(.horizontal, 7)
                                .frame(maxHeight: .infinity)
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .foregroundStyle(Color.orange)
                        .layoutPriority(1)
                        .help(title)
                    }
                }
                Spacer(minLength: 0)
            }
            .font(.ui(size: 11, weight: .medium))
            .foregroundStyle(Color.difText2)
            .padding(.horizontal, 6)
            .frame(height: Self.height - 1)
        }
        .background(Color.difPanel)
        .onChange(of: store.gitStatusProject?.id) { _, _ in
            if store.popup == .quickOpen, store.quickOpen.scope == .checkout { store.dismissPopup() }
        }
    }

    private func syncMenu(_ project: Project) -> some View {
        let status = project.status
        return Menu {
            ProjectRemoteItems(project: project)
        } label: {
            HStack(spacing: 5) {
                if project.activity != nil {
                    ProgressView().controlSize(.mini).scaleEffect(0.75).frame(width: UI.s(11), height: UI.s(11))
                } else {
                    Image(systemName: "arrow.triangle.2.circlepath")
                }
                if status.upstream != nil {
                    Text("↑\(status.ahead) ↓\(status.behind)").monospacedDigit().lineLimit(1)
                }
            }
            .padding(.horizontal, 5)
        }
        .menuStyle(.borderlessButton)
        .menuIndicator(.hidden)
        .fixedSize()
        .disabled(project.activity != nil)
        .help(project.activity ?? status.upstream.map { L("Compared with \($0) as of the last fetch", "与 \($0) 比较，以上次获取为准") }
              ?? L("Fetch, pull or push", "获取、拉取或推送"))
    }

    private func operationLabel(_ project: Project) -> String? {
        let count = project.status.conflictCount
        if count > 0 { return count == 1 ? L("1 conflict", "1 个冲突") : L("\(count) conflicts", "\(count) 个冲突") }
        return project.status.operation?.title
    }
}
