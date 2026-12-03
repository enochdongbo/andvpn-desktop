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
    stubBanner:
      "AndVPN 是元客户端：导入多协议 .andvpn，再选择 WireGuard / OpenVPN / V2Ray / IKEv2 / SoftEther / OpenConnect。",
    plannedBanner:
      "本系统上 {protocol} 辅助尚未完成 — 连接时会说明缺少的系统引擎 / Network Extension。",
    engineMissingBanner:
      "{protocol} 已接入 — 若连接提示缺少引擎，请安装系统客户端或可选 sidecar。",
    liveBanner: "系统隧道已建立。",
    needConfig: "请先在设置中导入 .andvpn，确保所选协议有配置。",
    protocol: "协议",
    server: "服务器",
    subscription: "订阅",
    noConfig: "导入 .andvpn 或协议配置文件以启用连接。",
    duration: "时长",
  },
  protocol: {
    choose: "选择协议",
    done: "完成",
    ready: "就绪",
    planned: "计划中",
    unavailable: "不可用",
    inConfig: "已配置",
    missingConfig: "无配置",
  },
  servers: {
    title: "节点",
    subtitle:
      "节点来自已导入的 .andvpn（仪表盘打包）。未导入时尝试公开 API，否则显示主节点占位。",
    load: "负载",
    current: "当前",
    empty: "暂无服务器 — 请在设置中导入配置。",
  },
  settings: {
    title: "设置",
    language: "语言",
    languageHint: "默认英文；中文文案已就绪。",
    protocols: "协议后端",
    protocolsHint: "精简安装：引擎使用系统已装或可选组件，基础应用只负责编排。",
    about: "关于",
    aboutBody:
      "跨平台桌面端（Tauri + Rust + Vue），覆盖 Windows / macOS / Linux。基于 AndVPN API 的元协议客户端，而非仅 WireGuard。",
    privileges: "权限",
    privilegesBody:
      "Windows 提权调用系统助手；macOS 使用 Network Extension 伴侣；Linux 调用 wg-quick / openvpn / nmcli / xray。",
    baseUrl: "API 主机",
    version: "版本",
  },
  import: {
    title: "配置导入",
    hint: "粘贴或选择多协议 .andvpn（v1 JSON 或 v2 清单）、andvpn:// 链接，或单个 WireGuard .conf。",
    chooseFile: "选择文件",
    pasteLabel: "粘贴配置",
    pastePlaceholder: "{ … } 或 [Interface] / [Peer] …",
    apply: "导入粘贴内容",
    loaded: "已加载：{name}",
    clear: "清除",
  },
} as const;
