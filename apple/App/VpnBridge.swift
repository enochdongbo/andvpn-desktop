import Foundation
import NetworkExtension

/// The C functions the Rust core calls. Arguments and answers are JSON text.
/// The matching declarations are in src-tauri/src/vpn/backend/store.rs.

@_cdecl("andvpn_ne_start")
public func andvpnStart(_ request: UnsafePointer<CChar>) -> UnsafeMutablePointer<CChar>? {
  precondition(!Thread.isMainThread, "Connecting waits for the main thread.")
  let data = Data(String(cString: request).utf8)
  let args = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] ?? [:]
  return answer(VpnController.shared.start(args))
}

@_cdecl("andvpn_ne_forget_ikev2")
public func andvpnForgetIkev2() -> UnsafeMutablePointer<CChar>? {
  answer(VpnController.shared.forgetIkev2())
}

@_cdecl("andvpn_ne_stop")
public func andvpnStop() {
  VpnController.shared.stop()
}

@_cdecl("andvpn_ne_status")
public func andvpnStatus() -> UnsafeMutablePointer<CChar>? {
  answer(["state": VpnController.shared.state])
}

@_cdecl("andvpn_ne_traffic")
public func andvpnTraffic() -> UnsafeMutablePointer<CChar>? {
  answer(VpnController.shared.traffic())
}

@_cdecl("andvpn_ne_free")
public func andvpnFree(_ text: UnsafeMutablePointer<CChar>?) {
  free(text)
}

private func answer(_ value: [String: Any]) -> UnsafeMutablePointer<CChar>? {
  let data = (try? JSONSerialization.data(withJSONObject: value)) ?? Data("{}".utf8)
  return strdup(String(decoding: data, as: UTF8.self))
}
