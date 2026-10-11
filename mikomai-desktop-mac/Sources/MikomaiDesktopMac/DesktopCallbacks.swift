import SwiftUI
import AppKit
import Foundation
import Darwin
import MikomaiBindings
import MikomaiDesktopCore
import UniformTypeIdentifiers

typealias NativeWatch = WatchDefinition
// Notifications still arrive through the scheduler's compatibility listener.
struct LegacyWatchNotice: Decodable { let message: String }

struct WatchAlert: Identifiable {
    let id = UUID()
    let message: String
}

final class WatchCallbackBox: @unchecked Sendable {
    let onNotification: @Sendable (Data) -> Void
    init(onNotification: @escaping @Sendable (Data) -> Void) {
        self.onNotification = onNotification
    }
}

func watchNotificationBridge(notificationJSON: UnsafePointer<CChar>?, context: UnsafeMutableRawPointer?) {
    guard let context, let notificationJSON else { return }
    let box = Unmanaged<WatchCallbackBox>.fromOpaque(context).takeUnretainedValue()
    box.onNotification(Data(String(cString: notificationJSON).utf8))
}

