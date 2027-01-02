// WireGuardKit does not expose its wg-quick parser as part of the Swift package.
// From andvpn-ios-macos, with the extra settings of disguised WireGuard added.
import Foundation
import WireGuardKit

enum WireGuardConfigurationParser {
    private enum Section {
        case interface
        case peer
    }

    private struct Peer {
        var publicKey: PublicKey?
        var preSharedKey: PreSharedKey?
        var allowedIPs = [IPAddressRange]()
        var endpoint: Endpoint?
        var persistentKeepAlive: UInt16?

        func configuration(line: Int) throws -> PeerConfiguration {
            guard let publicKey else {
                throw ParseError.invalidValue("PublicKey", line)
            }
            var configuration = PeerConfiguration(publicKey: publicKey)
            configuration.preSharedKey = preSharedKey
            configuration.allowedIPs = allowedIPs
            configuration.endpoint = endpoint
            configuration.persistentKeepAlive = persistentKeepAlive.map(String.init)
            return configuration
        }
    }

    private enum ParseError: LocalizedError {
        case invalidSection(Int)
        case invalidLine(Int)
        case invalidValue(String, Int)
        case missingPrivateKey
        case missingPeer

        var errorDescription: String? {
            switch self {
            case .invalidSection(let line):
                return "Invalid WireGuard section on line \(line)."
            case .invalidLine(let line):
                return "Invalid WireGuard setting on line \(line)."
            case .invalidValue(let key, let line):
                return "Invalid WireGuard \(key) on line \(line)."
            case .missingPrivateKey:
                return "WireGuard configuration is missing Interface PrivateKey."
            case .missingPeer:
                return "WireGuard configuration does not contain a peer."
            }
        }
    }

    static func parse(_ text: String) throws -> TunnelConfiguration {
        var section: Section?
        var interfacePrivateKey: PrivateKey?
        var interfaceAddresses = [IPAddressRange]()
        var interfaceDNS = [DNSServer]()
        var interfaceDNSSearch = [String]()
        var interfaceListenPort: UInt16?
        var interfaceMTU: UInt16?
        var peers = [PeerConfiguration]()
        var extras = [String: String]()
        var currentPeer: Peer?
        var currentPeerLine = 0

        func finishPeer() throws {
            guard let currentPeer else { return }
            peers.append(try currentPeer.configuration(line: currentPeerLine))
        }

        for (index, rawLine) in text.split(
            omittingEmptySubsequences: false,
            whereSeparator: \.isNewline
        ).enumerated() {
            let lineNumber = index + 1
            let content = rawLine
                .split(separator: "#", maxSplits: 1, omittingEmptySubsequences: false)
                .first
                .map(String.init)?
                .trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
            guard !content.isEmpty else { continue }

            if content.hasPrefix("[") && content.hasSuffix("]") {
                let name = content.dropFirst().dropLast().trimmingCharacters(in: .whitespacesAndNewlines)
                switch name.lowercased() {
                case "interface":
                    try finishPeer()
                    guard section == nil else { throw ParseError.invalidSection(lineNumber) }
                    section = .interface
                case "peer":
                    try finishPeer()
                    guard section != nil else { throw ParseError.invalidSection(lineNumber) }
                    currentPeer = Peer()
                    currentPeerLine = lineNumber
                    section = .peer
                default:
                    throw ParseError.invalidSection(lineNumber)
                }
                continue
            }

            guard
                let section,
                let separator = content.firstIndex(of: "=")
            else {
                throw ParseError.invalidLine(lineNumber)
            }
            let key = content[..<separator].trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            let value = content[content.index(after: separator)...]
                .trimmingCharacters(in: .whitespacesAndNewlines)

            switch section {
            case .interface:
                switch key {
                case "privatekey":
                    guard let key = PrivateKey(base64Key: value) else {
                        throw ParseError.invalidValue("PrivateKey", lineNumber)
                    }
                    interfacePrivateKey = key
                case "address":
                    interfaceAddresses = try value.split(separator: ",").map {
                        let address = $0.trimmingCharacters(in: .whitespacesAndNewlines)
                        guard let range = IPAddressRange(from: address) else {
                            throw ParseError.invalidValue("Address", lineNumber)
                        }
                        return range
                    }
                case "dns":
                    for item in value.split(separator: ",") {
                        let server = item.trimmingCharacters(in: .whitespacesAndNewlines)
                        if let dnsServer = DNSServer(from: server) {
                            interfaceDNS.append(dnsServer)
                        } else if !server.isEmpty {
                            interfaceDNSSearch.append(server)
                        }
                    }
                case "listenport":
                    guard let port = UInt16(value) else {
                        throw ParseError.invalidValue("ListenPort", lineNumber)
                    }
                    interfaceListenPort = port
                case "mtu":
                    guard let mtu = UInt16(value), mtu > 0 else {
                        throw ParseError.invalidValue("MTU", lineNumber)
                    }
                    interfaceMTU = mtu
                default:
                    extras[key] = value
                }
            case .peer:
                guard currentPeer != nil else { throw ParseError.invalidLine(lineNumber) }
                switch key {
                case "publickey":
                    guard let key = PublicKey(base64Key: value) else {
                        throw ParseError.invalidValue("PublicKey", lineNumber)
                    }
                    currentPeer?.publicKey = key
                case "presharedkey":
                    guard let key = PreSharedKey(base64Key: value) else {
                        throw ParseError.invalidValue("PresharedKey", lineNumber)
                    }
                    currentPeer?.preSharedKey = key
                case "allowedips":
                    currentPeer?.allowedIPs = try value.split(separator: ",").map {
                        let address = $0.trimmingCharacters(in: .whitespacesAndNewlines)
                        guard let range = IPAddressRange(from: address) else {
                            throw ParseError.invalidValue("AllowedIPs", lineNumber)
                        }
                        return range
                    }
                case "endpoint":
                    guard let endpoint = Endpoint(from: value) else {
                        throw ParseError.invalidValue("Endpoint", lineNumber)
                    }
                    currentPeer?.endpoint = endpoint
                case "persistentkeepalive":
                    guard let keepAlive = UInt16(value) else {
                        throw ParseError.invalidValue("PersistentKeepalive", lineNumber)
                    }
                    currentPeer?.persistentKeepAlive = keepAlive == 0 ? nil : keepAlive
                default:
                    break
                }
            }
        }

        try finishPeer()
        guard let privateKey = interfacePrivateKey else {
            throw ParseError.missingPrivateKey
        }
        guard !peers.isEmpty else {
            throw ParseError.missingPeer
        }

        var interface = InterfaceConfiguration(privateKey: privateKey)
        interface.addresses = interfaceAddresses
        interface.dns = interfaceDNS
        interface.dnsSearch = interfaceDNSSearch
        interface.listenPort = interfaceListenPort
        interface.mtu = interfaceMTU
        try apply(extras, to: &interface)
        return TunnelConfiguration(name: nil, interface: interface, peers: peers)
    }

    /// The settings that disguise WireGuard. Plain profiles have none of them.
    private static func apply(
        _ extras: [String: String],
        to interface: inout InterfaceConfiguration
    ) throws {
        func number(_ key: String) throws -> UInt16? {
            guard let text = extras[key.lowercased()], !text.isEmpty else { return nil }
            guard let value = UInt16(text) else { throw ParseError.invalidValue(key, 0) }
            return value
        }
        func text(_ key: String) -> String? {
            guard let value = extras[key], !value.isEmpty else { return nil }
            return value
        }
        interface.junkPacketCount = try number("Jc")
        interface.junkPacketMinSize = try number("Jmin")
        interface.junkPacketMaxSize = try number("Jmax")
        interface.initPacketJunkSize = try number("S1")
        interface.responsePacketJunkSize = try number("S2")
        interface.cookieReplyPacketJunkSize = try number("S3")
        interface.transportPacketJunkSize = try number("S4")
        interface.initPacketMagicHeader = text("h1")
        interface.responsePacketMagicHeader = text("h2")
        interface.underloadPacketMagicHeader = text("h3")
        interface.transportPacketMagicHeader = text("h4")
        interface.specialJunk1 = text("i1")
        interface.specialJunk2 = text("i2")
        interface.specialJunk3 = text("i3")
        interface.specialJunk4 = text("i4")
        interface.specialJunk5 = text("i5")
    }
}
