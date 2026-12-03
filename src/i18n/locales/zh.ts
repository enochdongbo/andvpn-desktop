export default {
  brand: "AndVPN",
  tagline: "一个客户端，全部协议。",
  nav: {
    connect: "连接",
    servers: "服务器",
    settings: "设置",
  },
  connect: {
    ready: "准备连接",
    connected: "已连接",
    connecting: "正在连接…",
    disconnecting: "正在断开…",
    failed: "连接失败",
    actionConnect: "连接",
    actionDisconnect: "断开",
    stubBanner: "隧道辅助尚未接入 — 当前为桌面端占位状态。",
    protocol: "协议",
    subscription: "订阅",
    noConfig: "导入 .andvpn 配置以解锁设备。",
    duration: "时长",
  },
  servers: {
    title: "节点",
    subtitle: "选择地区。真实隧道接入后会重写 endpoint。",
    load: "负载",
    current: "当前",
    empty: "暂无服务器",
  },
  settings: {
    title: "设置",
    language: "语言",
    languageHint: "默认英文；中文文案已就绪。",
    about: "关于",
    aboutBody:
      "跨平台桌面重建（Tauri + Rust + Vue），替代独立的 Windows C# 与 macOS Swift 客户端。",
    privileges: "权限",
    privilegesBody:
      "真实隧道需要提权：Windows 上的 WireGuard/Wintun 或 OpenVPN；macOS 上的 Network Extension 伴侣进程。",
    baseUrl: "API 主机",
    version: "版本",
  },
} as const;
