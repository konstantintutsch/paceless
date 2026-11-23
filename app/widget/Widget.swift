// Widget of today's tasks. The app writes them to widget.json next to its database and reloads the
// widget whenever they change, the widget only reads them.
import SwiftUI
import WidgetKit

struct Snapshot: Decodable {
    struct Task: Decodable {
        let title: String
        /// Color of its goal, none without one
        let color: String?
        let done: Bool
    }

    let day: String
    let tasks: [Task]

    /// The sandbox moves the home directory into its container, the file is in the real one
    static let url: URL = {
        let home = String(cString: getpwuid(getuid()).pointee.pw_dir)
        return URL(fileURLWithPath: home)
            .appendingPathComponent("Library/Application Support/Paceless/widget.json")
    }()

    /// Nil before the app has written the file
    static func load() -> Snapshot? {
        guard let data = try? Data(contentsOf: url) else { return nil }
        do {
            return try JSONDecoder().decode(Snapshot.self, from: data)
        } catch {
            fatalError("Failed to read \(url.path): \(error)")
        }
    }
}

struct Entry: TimelineEntry {
    let date: Date
    let snapshot: Snapshot?
}

struct Provider: TimelineProvider {
    func placeholder(in context: Context) -> Entry {
        Entry(date: Date(), snapshot: nil)
    }

    func getSnapshot(in context: Context, completion: @escaping (Entry) -> Void) {
        completion(Entry(date: Date(), snapshot: Snapshot.load()))
    }

    // Again at midnight, when the tasks left move to the new day
    func getTimeline(in context: Context, completion: @escaping (Timeline<Entry>) -> Void) {
        let now = Date()
        let midnight = Calendar.current.startOfDay(for: now.addingTimeInterval(86_400))
        let snapshot = Snapshot.load()
        completion(Timeline(
            entries: [Entry(date: now, snapshot: snapshot), Entry(date: midnight, snapshot: snapshot)],
            policy: .never
        ))
    }
}

extension Color {
    /// `#rrggbb` as the app stores goal colors
    init(hex: String) {
        let value = UInt32(hex.dropFirst(), radix: 16)!
        self.init(
            red: Double(value >> 16 & 0xff) / 255,
            green: Double(value >> 8 & 0xff) / 255,
            blue: Double(value & 0xff) / 255
        )
    }

    // Colors of the app's theme
    static let background = Color(light: 0xf4f3f0, dark: 0x1c1b1a)
    static let text = Color(light: 0x292826, dark: 0xebe9e5)
    static let muted = Color(light: 0x84817b, dark: 0x8b8883)

    init(light: UInt32, dark: UInt32) {
        self.init(nsColor: NSColor(name: nil) { appearance in
            let value = appearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua ? dark : light
            return NSColor(
                srgbRed: CGFloat(value >> 16 & 0xff) / 255,
                green: CGFloat(value >> 8 & 0xff) / 255,
                blue: CGFloat(value & 0xff) / 255,
                alpha: 1
            )
        })
    }
}

struct TodayView: View {
    let entry: Entry
    @Environment(\.widgetFamily) var family

    /// Open tasks from the most important. Those of an earlier day are left for today as well.
    var open: [Snapshot.Task] { entry.snapshot?.tasks.filter { !$0.done } ?? [] }

    /// Done tasks of today
    var done: Int {
        guard let snapshot = entry.snapshot, snapshot.day == day(entry.date) else { return 0 }
        return snapshot.tasks.count { $0.done }
    }

    var rows: Int { family == .systemLarge ? 10 : 4 }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline) {
                Text("Today")
                    .font(.headline)
                    .foregroundStyle(Color.text)
                Spacer()
                if done + open.count > 0 {
                    Text("\(done)/\(done + open.count)")
                        .font(.caption.monospacedDigit())
                        .foregroundStyle(Color.muted)
                }
            }
            if open.isEmpty {
                Spacer()
                Text("Nothing left for today")
                    .font(.callout)
                    .foregroundStyle(Color.muted)
                Spacer()
            } else {
                ForEach(Array(open.prefix(rows).enumerated()), id: \.offset) { index, task in
                    HStack(spacing: 8) {
                        Capsule()
                            .fill(task.color.map(Color.init(hex:)) ?? .clear)
                            .frame(width: 4, height: 14)
                        Text(task.title)
                            .font(index == 0 ? .callout.weight(.semibold) : .callout)
                            .foregroundStyle(index == 0 ? Color.text : Color.muted)
                            .lineLimit(1)
                    }
                }
                if open.count > rows {
                    Text("+\(open.count - rows)")
                        .font(.caption)
                        .foregroundStyle(Color.muted)
                }
                Spacer(minLength: 0)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .containerBackground(Color.background, for: .widget)
    }

    /// Local day as the app writes it
    func day(_ date: Date) -> String {
        let formatter = DateFormatter()
        formatter.calendar = Calendar(identifier: .gregorian)
        formatter.dateFormat = "yyyy-MM-dd"
        return formatter.string(from: date)
    }
}

@main
struct TodayWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "today", provider: Provider()) { entry in
            TodayView(entry: entry)
        }
        .configurationDisplayName("Today")
        .description("The tasks left for today, the next one first.")
        .supportedFamilies([.systemSmall, .systemMedium, .systemLarge])
    }
}
