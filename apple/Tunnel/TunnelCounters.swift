import Darwin
import Foundation

/// Bytes that crossed the tunnel interface, for engines that do not count.
enum TunnelCounters {
  // UTUN_OPT_IFNAME and SYSPROTO_CONTROL, which Swift does not import.
  private static let interfaceNameOption: Int32 = 2
  private static let controlProtocol: Int32 = 2

  static func reply(_ descriptor: Int32?) -> Data? {
    guard let descriptor, let name = interfaceName(descriptor) else { return nil }
    var list: UnsafeMutablePointer<ifaddrs>?
    guard getifaddrs(&list) == 0 else { return nil }
    defer { freeifaddrs(list) }
    var next = list
    while let entry = next?.pointee {
      next = entry.ifa_next
      guard let address = entry.ifa_addr, address.pointee.sa_family == UInt8(AF_LINK),
        let data = entry.ifa_data, String(cString: entry.ifa_name) == name
      else { continue }
      let totals = data.assumingMemoryBound(to: if_data.self).pointee
      let reply = ["rxBytes": Int64(totals.ifi_ibytes), "txBytes": Int64(totals.ifi_obytes)]
      return try? JSONSerialization.data(withJSONObject: reply)
    }
    return nil
  }

  private static func interfaceName(_ descriptor: Int32) -> String? {
    var buffer = [CChar](repeating: 0, count: Int(IFNAMSIZ))
    var length = socklen_t(buffer.count)
    guard getsockopt(descriptor, controlProtocol, interfaceNameOption, &buffer, &length) == 0
    else { return nil }
    return String(cString: buffer)
  }
}
