extension AppStore {
    var gitStatusProject: Project? {
        guard !gitMissing, !isComparisonWindow, groupInView == nil, let project = currentProject,
              project.hasLoaded, !project.needsAccess, project.errorMessage == nil else { return nil }
        return project
    }

    func revealGitOperation(in project: Project) {
        guard gitStatusProject?.id == project.id else { return }
        terminals.leaveMaximized()
        if currentProject?.id != project.id { select(project) }
        endComparison(in: project)
        setTab(.changes)
        guard let conflict = project.changes.first(where: { $0.kind == .conflicted }) else { return }
        project.filter = ""
        for id in ChangeTree.ancestors(of: conflict.path, in: project.collapsed) {
            project.collapsed.remove(id)
        }
        project.followsList = true
        project.browsedPath = nil
        let id = ChangeRow.fileID(conflict)
        project.selectedChangeID = id
        project.selectedChangeIDs = [id]
        project.conflictRevealToken += 1
        changeSelectionChanged(project)
        revealViewer()
    }
}
