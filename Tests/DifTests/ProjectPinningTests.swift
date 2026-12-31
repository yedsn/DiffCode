import XCTest
@testable import DifKit

@MainActor
final class ProjectPinningTests: XCTestCase {
    func testPinsKeepTheirOwnOrderAndPersistOnlyListedRepositories() {
        let defaults = UserDefaults.standard
        let saved = defaults.object(forKey: "pinnedProjects")
        let place = Settings.shared.projectPlace
        defer {
            defaults.set(saved, forKey: "pinnedProjects")
            Settings.shared.projectPlace = place
        }
        Settings.shared.projectPlace = .list
        let store = AppStore()
        let group = "/code/clients"
        let api = Project(url: URL(fileURLWithPath: group + "/api"))
        let remote = Project(url: URL(projectKey: "ssh://me@example.com/srv/web"))
        let tools = Project(url: URL(fileURLWithPath: "/code/tools"))
        let worktree = Project(url: URL(fileURLWithPath: "/code/api-fix"))
        worktree.worktreeOf = api.id
        worktree.isDerived = true
        worktree.isDormant = true
        api.needsAccess = true
        store.projects = [api, remote, tools, worktree]
        store.projectGroups = [group]
        store.collapsedProjects = [group]
        store.selectedProjectID = tools.id

        store.togglePinnedProject(api)
        store.togglePinnedProject(remote)
        store.stepPinnedProject(api.key, by: -1)
        store.togglePinnedProject(tools)
        store.togglePinnedProject(worktree)
        XCTAssertEqual(store.pinnedProjectKeys, [tools.key, api.key, remote.key])
        XCTAssertEqual(store.projects.map { $0.key }, [api.key, remote.key, tools.key, worktree.key])
        XCTAssertEqual(store.selectedProjectID, tools.id)
        XCTAssertEqual(store.pinnedProjects.first { $0.project === api }?.worktrees.map { $0.id }, [worktree.id])
        XCTAssertEqual(store.collapsedProjects, [group])
        store.togglePinnedProject(api)
        XCTAssertEqual(store.pinnedProjects.map { $0.project.id }, [tools.id, remote.id])
        XCTAssertEqual(store.selectedProjectID, tools.id)
        store.togglePinnedProject(api)
        store.stepPinnedProject(api.key, by: 1)

        let restored = AppStore()
        restored.projects = [api, remote, tools]
        restored.restorePinnedProjects(from: defaults)
        XCTAssertEqual(restored.pinnedProjectKeys, [tools.key, api.key, remote.key])
        Settings.shared.projectPlace = .tabs
        XCTAssertTrue(restored.pinnedProjects.isEmpty)
        Settings.shared.projectPlace = .list
        XCTAssertEqual(restored.pinnedProjects.map { $0.project.id }, [tools.id, api.id, remote.id])
        restored.projects.removeAll { $0.id == api.id }
        restored.savePinnedProjects(to: defaults)
        restored.projects.append(api)
        restored.restorePinnedProjects(from: defaults)
        XCTAssertEqual(restored.pinnedProjectKeys, [tools.key, remote.key])
        tools.errorMessage = "fatal: not a git repository (or any parent directory): .git"
        remote.errorMessage = "Connection refused"
        restored.savePinnedProjects(to: defaults)
        XCTAssertEqual(restored.pinnedProjectKeys, [remote.key])
        worktree.stopWatching()
    }

    func testPinnedDropTargetsFollowRepositoryBlocks() {
        let api = UUID(), portal = UUID(), ordinary = UUID()
        let start = SidebarView.dividerHeight + SidebarView.rowSpacing
        let step = SidebarView.rowHeight + SidebarView.rowSpacing
        var layout = ListLayout(folded: false, firstAside: nil)
        layout.pinnedSlots = [.init(top: start, aside: false, root: api),
                              .init(top: start + 2 * step, aside: false, root: portal)]
        layout.pinnedEnd = start + 3 * step
        layout.slots = [.init(top: layout.pinnedEnd, aside: false, root: ordinary)]
        layout.end = layout.pinnedEnd + step
        XCTAssertEqual(SidebarView.dropTarget(at: start + step, in: layout, pinned: true)?.before, portal)
        XCTAssertEqual(SidebarView.dropTarget(at: start, in: layout, pinned: true)?.before, api)
        XCTAssertNil(SidebarView.dropTarget(at: layout.pinnedEnd + 5, in: layout, pinned: true))
        XCTAssertNil(SidebarView.dropTarget(at: start, in: layout, pinned: false))
        XCTAssertEqual(SidebarView.dropTarget(at: layout.pinnedEnd + 5, in: layout, pinned: false)?.before, ordinary)
    }
}
