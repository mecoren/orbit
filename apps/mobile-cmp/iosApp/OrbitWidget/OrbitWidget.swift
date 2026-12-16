import WidgetKit
import SwiftUI

/// 与 Kotlin 侧 `WidgetPlatform.ios.kt` 共用 App Group UserDefaults：
/// - `orbit_widget_snapshot`：JSON `{updatedAt,count,items:[{id,title,priority,done}]}`
/// - `orbit_widget_toggles`：JSON 数组 `[{taskId,done}]`，扩展勾选后追加，应用回前台落库。
private let appGroup = "group.cn.wait.orbit.cmp"

struct OrbitWidgetItem: Codable, Identifiable {
    let id: Int64
    let title: String
    let priority: Int
    let done: Bool
}

struct OrbitWidgetSnapshot: Codable {
    let updatedAt: Int64
    let count: Int
    let items: [OrbitWidgetItem]
}

struct OrbitWidgetToggle: Codable {
    let taskId: Int64
    let done: Bool
}

struct OrbitEntry: TimelineEntry {
    let date: Date
    let count: Int
    let items: [OrbitWidgetItem]
}

struct OrbitProvider: TimelineProvider {
    func placeholder(in context: Context) -> OrbitEntry {
        OrbitEntry(date: Date(), count: 0, items: [])
    }

    func load() -> OrbitEntry {
        let defaults = UserDefaults(suiteName: appGroup)
        guard let raw = defaults?.string(forKey: "orbit_widget_snapshot"),
              let data = raw.data(using: .utf8),
              let snap = try? JSONDecoder().decode(OrbitWidgetSnapshot.self, from: data)
        else { return OrbitEntry(date: Date(), count: 0, items: []) }
        return OrbitEntry(date: Date(), count: snap.count, items: Array(snap.items.prefix(5)))
    }

    func getSnapshot(in context: Context, completion: @escaping (OrbitEntry) -> Void) {
        completion(load())
    }

    func getTimeline(in context: Context, completion: @escaping (Timeline<OrbitEntry>) -> Void) {
        let entry = load()
        completion(Timeline(entries: [entry], policy: .after(Date().addingTimeInterval(15 * 60))))
    }
}

func appendToggle(_ taskId: Int64, _ done: Bool) {
    let defaults = UserDefaults(suiteName: appGroup)
    var list: [OrbitWidgetToggle] = []
    if let raw = defaults?.string(forKey: "orbit_widget_toggles"),
       let data = raw.data(using: .utf8),
       let decoded = try? JSONDecoder().decode([OrbitWidgetToggle].self, from: data) {
        list = decoded
    }
    list.append(OrbitWidgetToggle(taskId: taskId, done: done))
    if let encoded = try? JSONEncoder().encode(list), let text = String(data: encoded, encoding: .utf8) {
        defaults?.set(text, forKey: "orbit_widget_toggles")
    }
    WidgetCenter.shared.reloadAllTimelines()
}

struct OrbitWidgetEntryView: View {
    var entry: OrbitEntry

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Text("循迹 · 今日")
                    .font(.headline)
                Spacer()
                Text("\(entry.count)")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            if entry.items.isEmpty {
                Text("今天没有待办")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            } else {
                ForEach(entry.items) { item in
                    Button {
                        appendToggle(item.id, !item.done)
                    } label: {
                        HStack(spacing: 6) {
                            Image(systemName: item.done ? "checkmark.circle.fill" : "circle")
                            Text(item.title)
                                .font(.caption)
                                .lineLimit(1)
                            Spacer()
                        }
                    }
                    .buttonStyle(.plain)
                }
            }
        }
        .padding()
    }
}

@main
struct OrbitWidget: Widget {
    let kind: String = "OrbitWidget"

    var body: some WidgetConfiguration {
        StaticConfiguration(kind: kind, provider: OrbitProvider()) { entry in
            OrbitWidgetEntryView(entry: entry)
        }
        .configurationDisplayName("循迹今日待办")
        .description("显示今日截止与逾期任务，可直接勾选完成。")
        .supportedFamilies([.systemSmall, .systemMedium])
    }
}
