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

    func canAssignProjectGroup(_ project: Project) -> Bool {
        guard isMainWindow, !project.isDerived, let index = projects.firstIndex(where: { $0.id == project.id }) else { return false }
        return projectParents[index] == nil
    }

    func projectsForGroupAssignment(_ keys: Set<String>) -> [Project] {
        guard isMainWindow else { return [] }
        let parents = projectParents
        return projects.indices.compactMap { index in
            let project = projects[index]
            return parents[index] == nil && !project.isDerived && keys.contains(project.key) ? project : nil
        }
    }

    func assign(_ project: Project, toGroup folder: String?) {
        if let folder {
            assignProjects([project.key], toGroup: folder)
            return
        }
        guard canAssignProjectGroup(project) else { return }
        manualGroupMembers[project.key] = nil
        select(project)
        updateDormancy()
        persistProjects()
    }

    func assignProjects(_ keys: Set<String>, toGroup folder: String) {
        guard projectGroups.contains(folder) else { return }
        let moved = projectsForGroupAssignment(keys).filter { projectGroupIndex(for: $0.key).map { projectGroups[$0] } != folder }
        guard !moved.isEmpty else { return }
        for project in moved { manualGroupMembers[project.key] = folder }
        collapsedProjects.remove(folder)
        selectGroup(folder)
        updateDormancy()
        persistProjects()
    }

    /// Reorder only the group's member slots so its position among other projects stays put.
    func moveProject(_ id: UUID, withinGroup folder: String, before: UUID?) {
        guard ordersProjectsByHand, let index = projects.firstIndex(where: { $0.id == id }),
              projectParents[index] == nil, projectGroupIndex(for: projects[index].key).map({ projectGroups[$0] }) == folder,
              let slots = projectSiblingGroups.first(where: { $0.contains(index) }) else { return }
        var members = slots.map { projects[$0] }
        guard let from = members.firstIndex(where: { $0.id == id }), before != id else { return }
        let moved = members.remove(at: from)
        let to: Int
        if let before {
            guard let index = members.firstIndex(where: { $0.id == before }) else { return }
            to = index
        } else {
            to = members.count
        }
        guard from != to else { return }
        members.insert(moved, at: to)
        for (slot, project) in zip(slots, members) { projects[slot] = project }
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
