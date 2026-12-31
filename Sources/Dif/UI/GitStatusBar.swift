import SwiftUI

struct GitStatusBar: View {
    @Environment(AppStore.self) private var store
    @State private var syncFrame = CGRect.zero

    static var height: CGFloat { UI.s(25) + 1 }
    private static var itemHeight: CGFloat { UI.s(21) }

    var body: some View {
        VStack(spacing: 0) {
            Rectangle().fill(Color.difHairline).frame(height: 1)
            HStack(spacing: UI.s(2)) {
                if let project = store.gitStatusProject {
                    Button {
                        store.showQuickOpen(.checkout)
                    } label: {
                        let label = project.branchLabel
                        let font = NSFont.systemFont(ofSize: UI.s(11), weight: .medium)
                        let width = (label as NSString).size(withAttributes: [.font: font]).width.rounded(.up)
                        HStack(spacing: UI.s(4)) {
                            statusIcon("arrow.triangle.branch")
                            Text(label).lineLimit(1).truncationMode(.middle)
                                .frame(width: min(width + 2, UI.s(180)), alignment: .leading)
                            Image(systemName: "chevron.down").font(.ui(size: 8, weight: .medium))
                        }
                        .padding(.horizontal, UI.s(6))
                        .frame(height: Self.itemHeight)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .modifier(StatusItemHover())
                    .help(L("Switch branch · \(project.branchLabel)", "切换分支 · \(project.branchLabel)"))
                    syncMenu(project)
                    if let title = operationLabel(project) {
                        Button {
                            store.revealGitOperation(in: project)
                        } label: {
                            HStack(spacing: UI.s(4)) {
                                statusIcon(project.status.conflictCount > 0 ? "exclamationmark.triangle" : "arrow.triangle.merge")
                                Text(title).lineLimit(1)
                            }
                            .padding(.horizontal, UI.s(6))
                            .frame(height: Self.itemHeight)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .foregroundStyle(Color.difWarning)
                        .modifier(StatusItemHover())
                        .layoutPriority(1)
                        .help(title)
                    }
                }
                Spacer(minLength: 0)
            }
            .font(.ui(size: 11, weight: .medium))
            .foregroundStyle(Color.difText2)
            .padding(.horizontal, UI.s(4))
            .frame(height: Self.height - 1)
        }
        .background(Color.difPanel)
        .onChange(of: store.gitStatusProject?.id) { _, _ in
            if store.popup == .quickOpen, store.quickOpen.scope == .checkout { store.dismissPopup() }
        }
    }

    private func syncMenu(_ project: Project) -> some View {
        let status = project.status
        return Button {
            showSyncMenu(project)
        } label: {
            HStack(spacing: UI.s(4)) {
                if project.activity != nil {
                    ProgressView().controlSize(.mini).scaleEffect(0.75).frame(width: UI.s(12), height: UI.s(12))
                } else {
                    statusIcon("arrow.triangle.2.circlepath", size: 9.5)
                        .foregroundStyle(Color.difText2)
                }
                if status.upstream != nil {
                    Text("↑\(status.ahead) ↓\(status.behind)").monospacedDigit().lineLimit(1)
                        .foregroundStyle(status.ahead > 0 || status.behind > 0 ? Color.difText : Color.difText2)
                }
            }
            .padding(.horizontal, UI.s(6))
            .frame(height: Self.itemHeight)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .fixedSize()
        .modifier(StatusItemHover())
        .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { syncFrame = $0 }
        .accessibilityLabel(L("Git synchronization and graph", "Git 同步与 Git 树"))
        .accessibilityValue(status.upstream == nil ? "" : L("\(status.ahead) to push, \(status.behind) to pull", "待推送 \(status.ahead)，待拉取 \(status.behind)"))
        .help(project.activity ?? status.upstream.map { L("Compared with \($0) as of the last fetch", "与 \($0) 比较，以上次获取为准") }
              ?? L("Fetch, pull, push or show the Git graph", "获取、拉取、推送或打开 Git 树"))
    }

    private func showSyncMenu(_ project: Project) {
        guard let view = store.window?.contentView else { return }
        let state = project.status
        let busy = project.activity != nil
        let menu = NSMenu()
        let fetch = ClosureMenuItem(L("Fetch", "获取远程更新")) { store.fetch(in: project) }
        fetch.isAvailable = !busy
        menu.addItem(fetch)
        let pull = ClosureMenuItem(L("Update Project (Pull)…", "更新项目 (拉取)…")) { store.askToPull(in: project) }
        pull.isAvailable = !busy && state.branch != nil && state.operation == nil
        menu.addItem(pull)
        let push = ClosureMenuItem(L("Push…", "推送…")) { store.push(in: project) }
        push.isAvailable = !busy && state.branch != nil
        menu.addItem(push)
        menu.addItem(.separator())
        menu.addItem(ClosureMenuItem(L("Branches and Git Graph…", "分支与 Git 树…")) {
            if store.gitStatusProject?.id == project.id { store.toggleGitGraph() }
        })
        let y = view.isFlipped ? syncFrame.minY - menu.size.height : view.bounds.height - syncFrame.minY + menu.size.height
        menu.popUp(positioning: nil, at: NSPoint(x: syncFrame.minX, y: y), in: view)
    }

    private func statusIcon(_ symbol: String, size: CGFloat = 11) -> some View {
        Image(systemName: symbol)
            .font(.ui(size: size, weight: .medium))
            .frame(width: UI.s(12), height: UI.s(12))
    }

    private func operationLabel(_ project: Project) -> String? {
        let count = project.status.conflictCount
        if count > 0 { return count == 1 ? L("1 conflict", "1 个冲突") : L("\(count) conflicts", "\(count) 个冲突") }
        return project.status.operation?.title
    }
}

private struct StatusItemHover: ViewModifier {
    @State private var hovering = false

    func body(content: Content) -> some View {
        content
            .background(RoundedRectangle(cornerRadius: UI.s(4)).fill(hovering ? Color.difHover : Color.clear))
            .onHover { hovering = $0 }
    }
}
