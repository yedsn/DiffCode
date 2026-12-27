import AppKit

extension AppStore {
    static func isManualGroup(_ folder: String) -> Bool { folder.hasPrefix("diffcode-group:") }

    func projectGroupName(_ folder: String) -> String {
        projectGroupNames[folder] ?? (folder as NSString).lastPathComponent
    }

    func projectGroupIndex(for key: String) -> Int? {
        ProjectTree.group(of: key, in: projectGroups, membership: manualGroupMembers)
    }

    func projectLines(from rows: [ProjectTree.Row], collapsed: Set<String> = [], emptyGroups: Set<String>? = nil) -> [ProjectTree.Line] {
        let empty = (emptyGroups ?? Set(projectGroups)).filter(Self.isManualGroup)
        return ProjectTree.lines(rows: rows, paths: projects.map(\.key), groups: projectGroups, collapsed: collapsed,
                                 membership: manualGroupMembers, emptyGroups: empty)
    }

    var manualGroups: [String] { projectGroups.filter(Self.isManualGroup) }

    func canAssignProjectGroup(_ project: Project) -> Bool {
        guard isMainWindow, !project.isDerived, let index = projects.firstIndex(where: { $0.id == project.id }) else { return false }
        return projectParents[index] == nil
    }

    func assign(_ project: Project, toGroup folder: String?) {
        guard canAssignProjectGroup(project) else { return }
        if let folder, !manualGroups.contains(folder) { return }
        manualGroupMembers[project.key] = folder
        if let folder { selectGroup(folder) } else { select(project) }
        updateDormancy()
        persistProjects()
    }

    func askProjectGroupName(_ group: String? = nil) {
        guard isMainWindow else { return }
        let title = group.map { projectGroupName($0) } ?? ""
        var request = DialogRequest(style: .info, symbol: "folder",
                                    title: group == nil ? L("New Project Group", "新建项目分组") : L("Rename “\(title)”", "重命名“\(title)”"),
                                    confirmTitle: group == nil ? L("Create", "创建") : L("Rename", "重命名"))
        let requiresName = group.map(Self.isManualGroup) ?? true
        request.input = .init(placeholder: L("Group name", "分组名称"), text: title, problem: { text in
            requiresName && ProjectNames.cleaned(text, folderName: "") == nil
                ? L("Enter a group name", "请输入分组名称") : nil
        })
        request.onSubmit = { [weak self] text in
            guard let self else { return }
            if let group {
                guard self.projectGroups.contains(group) else { return }
                let name = ProjectNames.cleaned(text, folderName: (group as NSString).lastPathComponent)
                guard !Self.isManualGroup(group) || name != nil else { return }
                self.projectGroupNames[group] = name
            } else {
                guard let name = ProjectNames.cleaned(text, folderName: "") else { return }
                let key = "diffcode-group:" + UUID().uuidString
                self.projectGroups.append(key)
                self.projectGroupNames[key] = name
                self.selectGroup(key)
            }
            self.persistProjects()
        }
        ask(request)
    }
}
