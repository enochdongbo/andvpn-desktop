import Foundation
import NetworkExtension

/// Starts and stops the packet tunnel, or the system's own IKEv2 client.
/// Calls block their thread; the system answers on the main one.
final class VpnController {
  static let shared = VpnController()

  private static let providerBundleId = "com.ekddigital.andvpn.tunnel"
  /// Long enough for someone to read and answer the "allow VPN" question.
  private static let permissionWait: TimeInterval = 120
  private static let connectWait: TimeInterval = 30

  private let lock = NSLock()
  private var connection: NEVPNConnection?
  private var stopRequested = false

  var state: String {
    switch current()?.status {
    case .connected: return "connected"
    case .connecting, .reasserting: return "connecting"
    case .disconnecting: return "disconnecting"
    default: return "disconnected"
    }
  }

  func start(_ args: [String: Any]) -> [String: Any] {
    setStopRequested(false)
    let type = (args["protocol"] as? String ?? "").uppercased()
    let target: Result<NEVPNConnection, Error>?
    var options: [String: NSObject]?
    if type == "IPSEC" {
      target = wait(Self.permissionWait) { done in
        Ikev2Vpn.prepare(config: args["config"] as? String ?? "") { error in
          done(error.map { .failure($0) } ?? .success(Ikev2Vpn.connection))
        }
      }
    } else {
      options = Self.options(from: args)
      target = wait(Self.permissionWait) { done in Self.tunnelManager(done) }
    }
    switch target {
    case .success(let connection)?:
      return run(connection, options: options)
    case .failure(let error)?:
      return Self.failure(Self.describe(error))
    case nil:
      return Self.failure("macOS did not answer. Allow AndVPN to add a VPN, then try again.")
    }
  }

  func forgetIkev2() -> [String: Any] {
    let error: Error?? = wait(Self.connectWait) { done in
      Ikev2Vpn.forget { done($0) }
    }
    if case .some(.none) = error { return ["ok": true] }
    return Self.failure(error??.localizedDescription ?? "macOS did not answer.")
  }

  func stop() {
    setStopRequested(true)
    current()?.stopVPNTunnel()
  }

  func traffic() -> [String: Any] {
    guard let session = current() as? NETunnelProviderSession, session.status == .connected
    else { return [:] }
    let reply: [String: Any]? = wait(2) { done in
      do {
        try session.sendProviderMessage(Data("traffic".utf8)) { data in
          let value = data.flatMap { try? JSONSerialization.jsonObject(with: $0) }
          done(value as? [String: Any] ?? [:])
        }
      } catch {
        done([:])
      }
    }
    return reply ?? [:]
  }

  private func run(_ target: NEVPNConnection, options: [String: NSObject]?) -> [String: Any] {
    // "Stop" pressed while the permission question was open.
    if isStopRequested() { return Self.failure("Connection cancelled.") }
    lock.lock()
    connection = target
    lock.unlock()
    do {
      try target.startVPNTunnel(options: options)
    } catch {
      return Self.failure(Self.describe(error))
    }
    let deadline = Date().addingTimeInterval(Self.connectWait)
    var began = false
    let asked = Date()
    while Date() < deadline {
      switch target.status {
      case .connected:
        return ["ok": true]
      case .connecting, .reasserting:
        began = true
      case .disconnected, .invalid:
        // The status stays "disconnected" for a moment after the request.
        if began || isStopRequested() || Date().timeIntervalSince(asked) > 3 {
          return Self.failure(lastError(of: target))
        }
      default:
        break
      }
      Thread.sleep(forTimeInterval: 0.2)
    }
    target.stopVPNTunnel()
    return Self.failure("Timed out waiting for the server.")
  }

  private func lastError(of target: NEVPNConnection) -> String {
    let fallback = "The connection stopped before it was ready."
    guard #available(macOS 13.0, *) else { return fallback }
    let text: String? = wait(3) { done in
      target.fetchLastDisconnectError { done($0?.localizedDescription ?? fallback) }
    }
    return text ?? fallback
  }

  private static func tunnelManager(_ done: @escaping (Result<NEVPNConnection, Error>) -> Void) {
    NETunnelProviderManager.loadAllFromPreferences { managers, error in
      if let error { return done(.failure(error)) }
      let manager =
        managers?.first {
          ($0.protocolConfiguration as? NETunnelProviderProtocol)?.providerBundleIdentifier
            == providerBundleId
        } ?? NETunnelProviderManager()
      let settings = NETunnelProviderProtocol()
      settings.providerBundleIdentifier = providerBundleId
      // The profile is sent with each start and never saved here.
      settings.serverAddress = "AndVPN"
      manager.protocolConfiguration = settings
      manager.localizedDescription = "AndVPN"
      manager.isEnabled = true
      manager.saveToPreferences { error in
        if let error { return done(.failure(error)) }
        manager.loadFromPreferences { error in
          done(error.map { .failure($0) } ?? .success(manager.connection))
        }
      }
    }
  }

  private static func options(from args: [String: Any]) -> [String: NSObject] {
    var options: [String: NSObject] = [:]
    for key in ["protocol", "config", "xrayConfig", "endpoint", "dnsServer"] {
      if let value = args[key] as? String { options[key] = value as NSString }
    }
    if let port = args["port"] as? Int { options["port"] = port as NSNumber }
    return options
  }

  private static func describe(_ error: Error) -> String {
    let code = (error as NSError)
    if code.domain == NEVPNErrorDomain,
      code.code == NEVPNError.Code.configurationReadWriteFailed.rawValue
    {
      return "macOS needs your permission to add the VPN. Try again and choose Allow."
    }
    return error.localizedDescription
  }

  private static func failure(_ message: String) -> [String: Any] {
    ["ok": false, "error": message]
  }

  private func current() -> NEVPNConnection? {
    lock.lock()
    defer { lock.unlock() }
    return connection
  }

  private func setStopRequested(_ value: Bool) {
    lock.lock()
    stopRequested = value
    lock.unlock()
  }

  private func isStopRequested() -> Bool {
    lock.lock()
    defer { lock.unlock() }
    return stopRequested
  }

  /// Runs `work` on the main thread and waits for its answer here.
  private func wait<T>(_ seconds: TimeInterval, _ work: @escaping (@escaping (T) -> Void) -> Void)
    -> T?
  {
    let ready = DispatchSemaphore(value: 0)
    var value: T?
    DispatchQueue.main.async {
      work {
        value = $0
        ready.signal()
      }
    }
    return ready.wait(timeout: .now() + seconds) == .success ? value : nil
  }
}
