import XCTest
@testable import DifKit

final class GitStatusTests: GitFixture {
    @MainActor private func open(_ url: URL) -> (AppStore, Project) {
        let project = Project(url: url)
        let store = AppStore(single: SingleRepository(folder: url, roots: [], inRepository: true))
        store.projects = [project]
        store.selectedProjectID = project.id
        project.refresh()
        addTeardownBlock { @MainActor in project.stopWatching(); store.terminals.terminateAll() }
        return (store, project)
    }

    @MainActor private func waitFor(_ done: () -> Bool) async throws {
        for _ in 0..<400 {
            if done() { return }
            try await Task.sleep(for: .milliseconds(25))
        }
        XCTFail("Timed out waiting for Git status")
    }

    @MainActor private func choose(_ branch: String, in store: AppStore) async throws {
        store.showQuickOpen(.checkout)
        try await waitFor { !store.quickOpen.isIndexing }
        store.quickOpen.query = branch
        store.quickOpen.update()
        store.quickOpen.activate()
    }

    @MainActor func testBranchPickerTracksTheSelectedRepositoryAndChecksOutAFilteredBranch() async throws {
        try git("branch", "feature/local")
        try git("tag", "feature/tag")
        let remote = try addRemote()
        let other = try colleague(remote)
        try git("switch", "-qc", "feature/remote", in: other)
        try git("push", "-q", "origin", "feature/remote", in: other)
        try git("fetch", "-q", "origin")

        let (store, project) = open(root)
        try await waitFor { store.gitStatusProject?.id == project.id }
        let second = Project(url: other)
        store.projects.append(second)
        store.showQuickOpen(.checkout)
        store.select(second)
        XCTAssertNil(store.popup)
        try await waitFor { store.gitStatusProject?.id == second.id }
        store.select(project)

        store.showQuickOpen(.checkout)
        try await waitFor { !store.quickOpen.isIndexing }
        XCTAssertEqual(store.quickOpen.items.first?.id, "r:refs/heads/main")
        XCTAssertTrue(store.quickOpen.items.contains { $0.id == "r:refs/remotes/origin/feature/remote" })
        XCTAssertFalse(store.quickOpen.items.contains { $0.id == "r:refs/tags/feature/tag" })
        store.quickOpen.query = "feature/local"
        store.quickOpen.update()
        store.quickOpen.activate()
        try await waitFor { project.status.branch == "feature/local" }
        let checkedOut = try await output("branch", "--show-current")
        XCTAssertEqual(checkedOut, "feature/local")

        try await choose("origin/feature/remote", in: store)
        try await waitFor { project.status.branch == "feature/remote" }
        XCTAssertEqual(project.status.upstream, "origin/feature/remote")
        project.needsAccess = true
        XCTAssertNil(store.gitStatusProject)
    }

    @MainActor func testPickerUsesTheExistingWorktreeAndProtectsLocalEdits() async throws {
        let linked = scratch.appendingPathComponent("linked")
        try git("worktree", "add", "-qb", "feature/linked", linked.path)
        try git("switch", "-qc", "feature/different")
        _ = try await commit("a.txt", "On the other branch\n", "Different text")
        try git("switch", "-q", "main")
        try write("a.txt", "Local edits\n")

        let (store, project) = open(root)
        let worktree = Project(url: linked)
        store.projects.append(worktree)
        try await waitFor { store.gitStatusProject?.id == project.id }
        try await choose("feature/different", in: store)
        try await waitFor { store.popup == .dialog }
        let branch = try await output("branch", "--show-current")
        XCTAssertEqual(branch, "main")
        XCTAssertEqual(try read("a.txt"), "Local edits\n")
        store.answerDialog(confirmed: false)

        try await choose("feature/linked", in: store)
        try await waitFor { store.gitStatusProject?.id == worktree.id }
        XCTAssertEqual(worktree.status.branch, "feature/linked")
        XCTAssertEqual(try read("a.txt"), "Local edits\n")
    }

    @MainActor func testStatusFollowsARepositoryAndClearsForTheGroup() async throws {
        try git("switch", "--detach", "HEAD")
        let (store, project) = open(root)
        let head = try await output("rev-parse", "HEAD")
        try await waitFor { store.gitStatusProject?.id == project.id }
        XCTAssertEqual(project.branchLabel, String(head.prefix(7)))

        let group = scratch.standardizedFileURL.path
        store.projectGroups = [group]
        store.showQuickOpen(.checkout)
        store.selectGroup(group)
        XCTAssertNil(store.popup)
        XCTAssertNil(store.gitStatusProject)

        store.select(project)
        XCTAssertEqual(store.gitStatusProject?.id, project.id)
        store.projects = []
        XCTAssertNil(store.gitStatusProject)
    }
}
