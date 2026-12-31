import Foundation

extension AppStore {
    var showsPinnedProjects: Bool { isMainWindow && settings.projectPlace == .list }

    func canPinProject(_ project: Project) -> Bool {
        !project.isDerived && project.worktreeOf == nil
            && project.errorMessage?.hasPrefix("fatal: not a git repository") != true
    }

    var pinnedProjects: [(project: Project, worktrees: [Project])] {
        guard showsPinnedProjects, !pinnedProjectKeys.isEmpty else { return [] }
        let byKey = Dictionary(projects.map { ($0.key, $0) }, uniquingKeysWith: { first, _ in first })
        var worktrees: [UUID: [Project]] = [:]
        for project in projects {
            if let owner = project.worktreeOf { worktrees[owner, default: []].append(project) }
        }
        return pinnedProjectKeys.compactMap { key in
            guard let project = byKey[key], canPinProject(project) else { return nil }
            return (project, worktrees[project.id] ?? [])
        }
    }

    func togglePinnedProject(_ project: Project) {
        guard showsPinnedProjects, canPinProject(project),
              projects.contains(where: { $0.id == project.id }) else { return }
        if let index = pinnedProjectKeys.firstIndex(of: project.key) {
            pinnedProjectKeys.remove(at: index)
        } else {
            pinnedProjectKeys.insert(project.key, at: 0)
        }
        savePinnedProjects(to: .standard)
        updateDormancy()
    }

    func movePinnedProject(_ key: String, before next: String?) {
        guard key != next, pinnedProjectKeys.contains(key),
              next.map(pinnedProjectKeys.contains) ?? true else { return }
        var order = pinnedProjectKeys.filter { $0 != key }
        order.insert(key, at: next.flatMap { order.firstIndex(of: $0) } ?? order.count)
        guard order != pinnedProjectKeys else { return }
        pinnedProjectKeys = order
        savePinnedProjects(to: .standard)
    }

    func stepPinnedProject(_ key: String, by delta: Int) {
        let keys = pinnedProjects.map { $0.project.key }
        guard let index = keys.firstIndex(of: key), keys.indices.contains(index + delta) else { return }
        let next = index + delta + (delta > 0 ? 1 : 0)
        movePinnedProject(key, before: keys.indices.contains(next) ? keys[next] : nil)
    }

    func restorePinnedProjects(from defaults: UserDefaults) {
        let saved = defaults.stringArray(forKey: "pinnedProjects") ?? []
        pinnedProjectKeys = validPinnedProjectKeys(saved)
        if pinnedProjectKeys != saved { defaults.set(pinnedProjectKeys, forKey: "pinnedProjects") }
    }

    func savePinnedProjects(to defaults: UserDefaults) {
        let valid = validPinnedProjectKeys(pinnedProjectKeys)
        if valid != pinnedProjectKeys { pinnedProjectKeys = valid }
        if (defaults.stringArray(forKey: "pinnedProjects") ?? []) != valid {
            defaults.set(valid, forKey: "pinnedProjects")
        }
    }

    private func validPinnedProjectKeys(_ keys: [String]) -> [String] {
        guard !keys.isEmpty else { return [] }
        var listed = Set(projects.lazy.filter { self.canPinProject($0) }.map { $0.key })
        return keys.filter { listed.remove($0) != nil }
    }
}
