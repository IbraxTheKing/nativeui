internal import CNativeUI
internal import Dispatch

#if canImport(Glibc)
internal import Glibc
#elseif canImport(Musl)
internal import Musl
#elseif os(Windows)
internal import WinSDK
#elseif canImport(CoreFoundation)
internal import CoreFoundation
#endif

/// Fait servir par la boucle de NativeUI la file principale de Dispatch, où attendent les tâches
/// du `MainActor` et `DispatchQueue.main`. Sans cela, rien ne reviendrait après un `await`.
/// Sous macOS et iOS, la boucle du système le fait déjà.
@MainActor
enum MainLoop {
#if os(macOS) || os(iOS)
    static func attach(headless: Bool) {
        guard headless else { return }
        // La boucle des tests n'est pas celle du système.
        let timer = nui_timer_create(5)
        let serve = Callback { _ in CFRunLoopRunInMode(.defaultMode, 0, false) }
        _ = nui_object_connect(timer, NUI_EVENT_TIMEOUT, Callback.run, serve.retained(), Callback.destroy)
        _ = nui_timer_start(timer)
    }

    /// Sert la file une milliseconde, sans la boucle.
    static func drain() { CFRunLoopRunInMode(.defaultMode, 0.001, false) }
#else
    static func attach(headless: Bool) {
        _ = watcher
        // Ce qui attendait avant l'application.
        serve()
    }

    /// Un seul thread par processus : il attend le signal de la file, puis réveille la boucle.
    private static let watcher: Void = {
#if os(Windows)
        nonisolated(unsafe) let signal = _dispatch_get_main_queue_port_4CF()
#else
        let signal = _dispatch_get_main_queue_port_4CF()
#endif
        DispatchQueue(label: "ax.ibr.nativeui.main-queue", qos: .userInteractive).async {
            while true {
#if os(Windows)
                WaitForSingleObject(signal, INFINITE)
#else
                var descriptor = pollfd(fd: signal, events: Int16(POLLIN), revents: 0)
                if poll(&descriptor, 1, -1) < 1 { continue }
                var count: UInt64 = 0
                _ = read(signal, &count, 8)
#endif
                serve()
            }
        }
    }()

    /// Sert la file une milliseconde, sans la boucle.
    static func drain() {
        _ = DispatchSemaphore(value: 0).wait(timeout: .now() + .milliseconds(1))
        _dispatch_main_queue_callback_4CF(nil)
    }

    private nonisolated static func serve() {
        _ = nui_application_post({ _, _ in _dispatch_main_queue_callback_4CF(nil) }, nil, nil)
    }
#endif
}
