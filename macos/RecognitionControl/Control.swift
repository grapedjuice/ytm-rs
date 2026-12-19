import AppIntents
import AppKit
import SwiftUI
import WidgetKit

struct RecognizeSong: AppIntent {
    static let title: LocalizedStringResource = "recognize-song"
    static let isDiscoverable = false

    func perform() async throws -> some IntentResult {
        // Target the enclosing copy, including portable installations. Launch Services
        // delivers the URL to the same app on both a cold and a warm launch.
        let app = Bundle.main.bundleURL.deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
        let configuration = NSWorkspace.OpenConfiguration()
        configuration.activates = false
        configuration.allowsRunningApplicationSubstitution = false
        _ = try await NSWorkspace.shared.open(
            [URL(string: "ytm-rs-recognition://listen")!],
            withApplicationAt: app, configuration: configuration)
        return .result()
    }
}

@main
struct RecognitionWidgets: WidgetBundle {
    var body: some Widget {
        RecognitionControl()
    }
}

struct RecognitionControl: ControlWidget {
    var body: some ControlWidgetConfiguration {
        StaticControlConfiguration(kind: "io.github.grapedjuice.ytm-rs.recognize") {
            ControlWidgetButton(action: RecognizeSong()) {
                Label("recognize-song", systemImage: "waveform.circle")
            }
        }
        .displayName("recognize-song")
    }
}
