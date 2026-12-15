const $ = s => document.querySelector(s);

const i18n = {
  'zh-CN': {
    navDemo: '交互演示',
    navFeatures: '核心特性',
    navDownload: '下载安装',
    navCta: '下载 v0.2.2',
    heroBadge: 'v0.2.2 正式发布 · Windows / macOS / Linux 三端原生桌面应用',
    heroTitle: '让远端服务器安全共享本机代理',
    heroSub: '基于 Rust (russh) 与 Tauri 2 构建的 SSH 反向隧道桌面工作台。支持 Remote IDE 代理自动同步、一键开启 PermitUserEnvironment、免密私钥配置、ProxyJump 跳板机与精简容器自动回退。',
    heroDownload: '获取三端安装包',
    heroTry: '在线交互体验',
    pillLoopback: '仅监听 127.0.0.1 回环 · 拒绝公网暴露',
    pillKeychain: 'TOFU 指纹校验 · 系统钥匙串 + zeroize',
    pillZeroInspect: '零流量内容窥探 · 仅统计原子字节计数',
    demoNotice: '浏览器交互演示 · 无真实网络请求',
    serversLabel: '服务器',
    addServer: '添加服务器',
    importSsh: '导入 ~/.ssh/config',
    localProxyLabel: '本机代理',
    demoAvailable: '演示可用',
    settingsLabel: '偏好设置 & NO_PROXY',
    routeTitle: '隧道拓扑路径',
    remoteListen: '远端监听',
    loopbackOnly: '仅远端 127.0.0.1 可访问',
    sshTunnel: 'SSH 隧道',
    localProxyNode: '本机代理',
    localNetwork: '经由本机网络出站',
    proxyCommands: '代理命令模板',
    diagnose: '远端诊断',
    encryptedBadge: 'russh · TOFU 指纹已校验',
    trafficTitle: '实时流量',
    downloadRate: '下行速率',
    uploadRate: '上行速率',
    totalTraffic: '累计流量',
    proxyConfigTitle: '代理配置',
    detectProxy: '自动探测本机代理',
    proxyHostLabel: '本机代理地址',
    proxyPortLabel: '本机代理端口',
    protocolLabel: '代理协议',
    remotePortLabel: '远端监听端口',
    sessionTitle: '会话信息',
    jumpHostLabel: '跳板机',
    durationLabel: '连接时长',
    autoReconnectLabel: '自动重连',
    syncRemoteEnvLabel: '同步 ~/.ssh/environment',
    setupKeyBtn: '配置免密私钥 & SSH Config',
    testLocalProxy: '测试本机代理',
    activityTitle: '最近活动',
    clearLogs: '清空显示',
    featuresHeading: '为远程 Linux、GPU 容器与 Remote IDE 打造的工作台',
    f1Title: 'Remote IDE 代理同步 & 一键修复',
    f1Desc: '连接时自动写入 ~/.ssh/environment、断开自动清理；支持一键开启 PermitUserEnvironment 并用独立新会话验证生效，适配 Antigravity 与 VS Code Remote。',
    f2Title: '一键免密私钥 & ~/.ssh/config',
    f2Desc: '自动生成/复用 Ed25519 密钥、写入远端 authorized_keys 并原子更新本机 ~/.ssh/config，同时支持系统 ssh-agent 与批量导入。',
    f3Title: 'ProxyJump 跳板机多跳',
    f3Desc: '基于 russh direct-tcpip 通道穿透高校集群与内网堡垒机，跳板机与目标机各自独立 TOFU 校验，断连自动完整回收句柄。',
    f4Title: '精简容器兜底 & 实时流量',
    f4Desc: '无 ss/netstat 自动切 /proc/net/tcp，无 curl 自动切 python3 标准库；内置 1s 实时吞吐折线图与零内容窥探计数。',
    f5Title: '本机代理探测 + 多工具模板',
    f5Desc: '一键探测 Clash / Mihomo / v2rayN / Surge 回环端口；内置 Bash/Zsh、Fish、Git、pip、Docker、HuggingFace 与 Remote IDE 模板。',
    f6Title: '三端原生与零信任安全',
    f6Desc: '支持 Windows、macOS Universal 与 Linux，原生对接三大系统凭据库，远端强制 127.0.0.1 绑定并检测 GatewayPorts 越权。',
    downloadHeading: '下载 TunnelDesk 桌面客户端',
    downloadSub: '所有安装包均由 GitHub Actions 自动构建并附带 SHA256SUMS.txt 校验文件。',
    dlWinDesc: '提供 NSIS 安装包 (.exe)、MSI 安装包 (.msi) 与免安装便携版 (.zip)。',
    dlWinBtn: '下载 Windows 版',
    dlMacDesc: 'Apple Silicon (M1–M4) 与 Intel 通用镜像 (.dmg)，macOS 10.15+ 原生运行。',
    dlMacBtn: '下载 macOS Universal',
    dlLinuxDesc: '提供 .AppImage 与 .deb 安装包，支持 Freedesktop Secret Service 凭据库。',
    dlLinuxBtn: '下载 Linux 版',
    srvName: '服务器名称',
    srvHost: 'SSH 地址',
    srvPort: 'SSH 端口',
    srvUser: '用户名',
    authKey: 'SSH 私钥',
    authPass: '密码',
    authAgent: '系统 SSH Agent',
    keyPath: '私钥路径',
    enableJump: '通过跳板机连接 (ProxyJump)',
    jumpHostInput: '跳板机地址',
    jumpPortInput: '跳板机端口',
    jumpUserInput: '跳板机用户名',
    cancel: '取消',
    saveServer: '保存服务器',
    done: '完成',
    connected: '隧道已连接',
    connecting: '正在连接…',
    offline: '未连接',
    direct: '直连',
    viaJump: j => `经 ${j}`,
    btnConnect: '连接服务器',
    btnConnecting: '正在建立隧道…',
    btnDisconnect: '断开连接',
    channels: n => `活跃通道: ${n}`,
    summaryConnected: '连接正常 · 远端代理检查通过（演示）',
    summaryConnecting: '正在校验指纹与建立反向转发（演示）',
    summaryOffline: '隧道未连接，点击“连接服务器”启动演示',
    copyBtn: '复制命令',
    copied: '已复制到剪贴板',
    noLogs: '暂无活动记录。连接服务器后状态变更会显示在此处。',
  },
  'en-US': {
    navDemo: 'Live Demo',
    navFeatures: 'Features',
    navDownload: 'Download',
    navCta: 'Download v0.2.2',
    heroBadge: 'v0.2.2 Released · Native Desktop App for Windows, macOS & Linux',
    heroTitle: 'Share Your Local Proxy Over Secure SSH Tunnels',
    heroSub: 'Rust (russh) + Tauri 2 desktop workbench for remote Linux, GPU containers, and Remote IDEs. Features ~/.ssh/environment sync, one-click PermitUserEnvironment setup, passwordless SSH key provisioning, ProxyJump, and minimal-container fallbacks.',
    heroDownload: 'Download Installers',
    heroTry: 'Try Interactive Demo',
    pillLoopback: '127.0.0.1 Loopback-Only · Never Public',
    pillKeychain: 'TOFU Host Keys · OS Keychain + zeroize',
    pillZeroInspect: 'Zero Payload Inspection · Atomic Counters',
    demoNotice: 'Interactive Browser Sandbox · No Real Network Traffic',
    serversLabel: 'Servers',
    addServer: 'Add Server',
    importSsh: 'Import ~/.ssh/config',
    localProxyLabel: 'Local Proxy',
    demoAvailable: 'Simulated OK',
    settingsLabel: 'Settings & NO_PROXY',
    routeTitle: 'Tunnel Topology',
    remoteListen: 'Remote Listener',
    loopbackOnly: 'Remote 127.0.0.1 only',
    sshTunnel: 'SSH Tunnel',
    localProxyNode: 'Local Proxy',
    localNetwork: 'Exits via local network',
    proxyCommands: 'Proxy Templates',
    diagnose: 'Remote Diagnostics',
    encryptedBadge: 'russh · TOFU Verified',
    trafficTitle: 'Live Traffic',
    downloadRate: 'Download',
    uploadRate: 'Upload',
    totalTraffic: 'Transferred',
    proxyConfigTitle: 'Proxy Configuration',
    detectProxy: 'Auto-Detect Local Proxy',
    proxyHostLabel: 'Local Proxy Host',
    proxyPortLabel: 'Local Proxy Port',
    protocolLabel: 'Protocol',
    remotePortLabel: 'Remote Listen Port',
    sessionTitle: 'Session',
    jumpHostLabel: 'Jump Host',
    durationLabel: 'Uptime',
    autoReconnectLabel: 'Auto-Reconnect',
    syncRemoteEnvLabel: 'Sync ~/.ssh/environment',
    setupKeyBtn: 'Setup SSH Key & ~/.ssh/config',
    testLocalProxy: 'Test Local Proxy',
    activityTitle: 'Recent Activity',
    clearLogs: 'Clear',
    featuresHeading: 'Built for Remote Linux, GPU Containers & Remote IDEs',
    f1Title: 'Remote IDE Sync & One-Click Fix',
    f1Desc: 'Writes a managed proxy block to ~/.ssh/environment on connect and cleans it on disconnect; enables PermitUserEnvironment and verifies it in a fresh SSH session.',
    f2Title: 'One-Click SSH Key & ~/.ssh/config',
    f2Desc: 'Creates or reuses an Ed25519 key, installs it to authorized_keys, and atomically updates ~/.ssh/config — alongside system ssh-agent and batch import.',
    f3Title: 'ProxyJump Bastion Support',
    f3Desc: 'Tunnel through lab or corporate bastions via russh direct-tcpip with independent TOFU host-key verification and full teardown cleanup.',
    f4Title: 'Minimal-Host Fallbacks & Live Traffic',
    f4Desc: 'Falls back to /proc/net/tcp when ss/netstat are missing and python3 stdlib when curl is absent, paired with a 1s zero-inspection throughput sparkline.',
    f5Title: 'Auto-Detect & Multi-Shell Templates',
    f5Desc: 'Detects Clash/Mihomo, v2rayN, and Surge loopback ports; generates Bash/Zsh, Fish, Git, pip, Docker, HuggingFace, and Remote IDE snippets.',
    f6Title: 'Cross-Platform & Zero-Trust Safety',
    f6Desc: 'Native Windows, macOS Universal, and Linux builds with OS keychain storage, loopback-only binding, and GatewayPorts checks.',
    downloadHeading: 'Download TunnelDesk Desktop',
    downloadSub: 'Built automatically via GitHub Actions with SHA256SUMS.txt verification.',
    dlWinDesc: 'NSIS installer (.exe), MSI package (.msi), and portable zip archive (.zip).',
    dlWinBtn: 'Download for Windows',
    dlMacDesc: 'Universal .dmg for Apple Silicon (M1–M4) & Intel on macOS 10.15+.',
    dlMacBtn: 'Download macOS Universal',
    dlLinuxDesc: '.AppImage and .deb packages with Freedesktop Secret Service keyring.',
    dlLinuxBtn: 'Download for Linux',
    srvName: 'Server Name',
    srvHost: 'SSH Host',
    srvPort: 'SSH Port',
    srvUser: 'Username',
    authKey: 'Private Key',
    authPass: 'Password',
    authAgent: 'System SSH Agent',
    keyPath: 'Private Key Path',
    enableJump: 'Connect via Jump Host (ProxyJump)',
    jumpHostInput: 'Jump Host',
    jumpPortInput: 'Jump Port',
    jumpUserInput: 'Jump Username',
    cancel: 'Cancel',
    saveServer: 'Save Server',
    done: 'Done',
    connected: 'Connected',
    connecting: 'Connecting…',
    offline: 'Disconnected',
    direct: 'Direct',
    viaJump: j => `via ${j}`,
    btnConnect: 'Connect',
    btnConnecting: 'Establishing Tunnel…',
    btnDisconnect: 'Disconnect',
    channels: n => `Active Channels: ${n}`,
    summaryConnected: 'Healthy · Remote proxy probe passed (simulated)',
    summaryConnecting: 'Verifying host key and opening reverse forward (simulated)',
    summaryOffline: 'Disconnected. Click Connect to run the live demo.',
    copyBtn: 'Copy Snippet',
    copied: 'Copied to clipboard',
    noLogs: 'No activity yet. Connect a server to see live state transitions.',
  },
};

let locale = 'zh-CN';
let noProxy = 'localhost,127.0.0.1,::1,10.0.0.0/8';
let auth = 'agent';
let toastTimer;

const servers = [
  {
    id: 1, name: 'GPU 集群 · A100', host: '10.20.30.40', user: 'researcher', port: 22,
    auth: 'agent', jump: 'ops@bastion.lab.edu:2222', state: 'connected',
    proxy: '127.0.0.1', local: 7897, remote: 17892, protocol: 'http', reconnect: true,
    syncRemoteEnv: true, permitUserEnv: 'enabled', canConfigureSshd: true,
    started: Date.now() - 4820000, bytesDown: 184_520_000, bytesUp: 14_230_000,
    rateDown: 1_420_000, rateUp: 185_000, channels: 4,
    history: [
      { down: 420000, up: 60000 }, { down: 890000, up: 120000 }, { down: 1120000, up: 150000 },
      { down: 760000, up: 90000 }, { down: 1540000, up: 210000 }, { down: 1420000, up: 185000 },
    ],
    logs: [],
  },
  {
    id: 2, name: '实验室 GPU 容器', host: '10.1.3.100', user: 'root', port: 25753,
    auth: 'key', jump: null, state: 'connected',
    proxy: '127.0.0.1', local: 7897, remote: 17893, protocol: 'http', reconnect: true,
    syncRemoteEnv: true, permitUserEnv: 'disabled', canConfigureSshd: true,
    started: Date.now() - 320000, bytesDown: 12_840_000, bytesUp: 1_920_000,
    rateDown: 280_000, rateUp: 42_000, channels: 2,
    history: [
      { down: 140000, up: 24000 }, { down: 220000, up: 36000 }, { down: 280000, up: 42000 },
    ],
    logs: [],
  },
  {
    id: 3, name: '内网推理节点', host: '172.16.8.19', user: 'mlops', port: 2222,
    auth: 'agent', jump: 'jump@gw.internal:22', state: 'offline',
    proxy: '127.0.0.1', local: 10808, remote: 17894, protocol: 'socks5', reconnect: false,
    syncRemoteEnv: false, permitUserEnv: 'disabled', canConfigureSshd: false,
    started: 0, bytesDown: 0, bytesUp: 0, rateDown: 0, rateUp: 0, channels: 0,
    history: [], logs: [],
  },
];

let selected = 1;
const current = () => servers.find(s => s.id === selected);
const t = () => i18n[locale];
const esc = s => String(s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

function fmtBytes(n) {
  if (n < 1024) return `${n} B`;
  const units = ['KB', 'MB', 'GB'];
  let v = n / 1024, i = 0;
  while (v >= 1024 && i < units.length - 1) { v /= 1024; i++; }
  return `${v.toFixed(v >= 100 ? 0 : v >= 10 ? 1 : 2)} ${units[i]}`;
}
const fmtRate = n => `${fmtBytes(n)}/s`;

function sparkPoints(vals, w, h, maxVal) {
  if (!vals.length) return '';
  const pad = 2, uw = w - pad * 2, uh = h - pad * 2;
  if (vals.length === 1) {
    const y = pad + uh - (vals[0] / maxVal) * uh;
    return `${pad},${y.toFixed(1)} ${(w - pad).toFixed(1)},${y.toFixed(1)}`;
  }
  return vals.map((v, i) => {
    const x = pad + (i / (vals.length - 1)) * uw;
    const y = pad + uh - (v / maxVal) * uh;
    return `${x.toFixed(1)},${y.toFixed(1)}`;
  }).join(' ');
}

function toast(msg) {
  const el = $('#toast');
  el.textContent = msg;
  el.classList.add('visible');
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.remove('visible'), 3000);
}

function log(s, msg, warn = false) {
  s.logs.unshift({ time: new Date().toLocaleTimeString('en-GB', { hour12: false }), msg, warn });
  s.logs = s.logs.slice(0, 40);
  if (s.id === selected) renderLogs();
}

function applyLocale() {
  document.documentElement.lang = locale;
  $('#lang-toggle').textContent = locale === 'zh-CN' ? 'EN' : '中文';
  document.querySelectorAll('[data-i18n]').forEach(el => {
    const val = t()[el.dataset.i18n];
    if (typeof val === 'string') el.textContent = val;
  });
  render();
}

function renderLogs() {
  const s = current();
  $('#logs').innerHTML = s.logs.length
    ? s.logs.map(l => `<div class="log ${l.warn ? 'warn' : ''}"><time>${l.time}</time><span class="log-kind">${l.warn ? 'WARN' : 'INFO'}</span><span>${esc(l.msg)}</span></div>`).join('')
    : `<div class="log">${esc(t().noLogs)}</div>`;
}

function renderTraffic() {
  const s = current();
  const connected = s.state === 'connected';
  $('#traffic-panel').hidden = !connected;
  if (!connected) return;
  $('#active-channels').textContent = t().channels(s.channels);
  $('#rate-down').textContent = fmtRate(s.rateDown);
  $('#rate-up').textContent = fmtRate(s.rateUp);
  $('#total-bytes').textContent = `↓ ${fmtBytes(s.bytesDown)} · ↑ ${fmtBytes(s.bytesUp)}`;
  const maxRate = Math.max(1024, ...s.history.flatMap(x => [x.down, x.up]));
  $('#spark-down').setAttribute('points', sparkPoints(s.history.map(x => x.down), 220, 44, maxRate));
  $('#spark-up').setAttribute('points', sparkPoints(s.history.map(x => x.up), 220, 44, maxRate));
}

function render() {
  const s = current();
  const connected = s.state === 'connected', busy = s.state === 'connecting';
  $('#servers').innerHTML = servers.map(x => `
    <button type="button" class="server ${x.id === selected ? 'selected' : ''}" data-id="${x.id}">
      <i class="dot ${x.state === 'connected' ? '' : x.state === 'connecting' ? 'busy' : 'off'}"></i>
      <div><strong>${esc(x.name)}</strong><small>${esc(x.host)}${x.jump ? ' · Jump' : ''}</small></div>
    </button>
  `).join('');
  $('#server-count').textContent = String(servers.length).padStart(2, '0');
  $('#server-title').textContent = s.name;
  $('#server-address').textContent = `${s.user}@${s.host}:${s.port}`;
  $('#status').className = `status-pill ${connected ? '' : 'offline'}`;
  $('#status').innerHTML = `<i class="dot ${connected ? '' : busy ? 'busy' : 'off'}"></i>${connected ? t().connected : busy ? t().connecting : t().offline}`;
  $('#remote-route').textContent = `127.0.0.1:${s.remote}`;
  $('#ssh-route').textContent = `${s.host}:${s.port}`;
  $('#ssh-badge').textContent = s.jump ? 'PROXYJUMP' : 'SSH';
  $('#route-mode-tag').textContent = s.jump ? 'PROXYJUMP + REVERSE TUNNEL' : 'SSH REVERSE TUNNEL';
  $('#jump-route').textContent = s.jump ? t().viaJump(s.jump) : t().direct;
  $('#local-route').textContent = `${s.proxy}:${s.local}`;
  $('#sidebar-proxy').textContent = `${s.proxy}:${s.local}`;
  $('#proto-badge').textContent = s.protocol.toUpperCase();
  $('#route-dot').className = `dot ${connected ? '' : busy ? 'busy' : 'off'}`;
  $('#route-summary').textContent = connected ? t().summaryConnected : busy ? t().summaryConnecting : t().summaryOffline;
  $('#proxy-host').value = s.proxy;
  $('#proxy-port').value = s.local;
  $('#remote-port').value = s.remote;
  $('#protocol').value = s.protocol;
  for (const id of ['proxy-host', 'proxy-port', 'remote-port', 'protocol']) $('#' + id).disabled = connected || busy;
  $('#auth-label').textContent = s.auth === 'agent' ? t().authAgent : s.auth === 'key' ? t().authKey : t().authPass;
  $('#jump-detail').textContent = s.jump ?? t().direct;
  $('#reconnect').checked = s.reconnect;
  $('#sync-remote-env').checked = Boolean(s.syncRemoteEnv);
  $('#setup-key').disabled = !connected;
  const banner = $('#remote-env-banner');
  if (connected && s.syncRemoteEnv) {
    banner.hidden = false;
    if (s.permitUserEnv === 'enabled') {
      banner.className = 'remote-env-banner is-ok';
      banner.innerHTML = `<span>✓ ${locale === 'zh-CN'
        ? '已验证新 SSH 非交互式会话自动加载 ~/.ssh/environment（Antigravity / VS Code Remote 就绪）'
        : 'Verified ~/.ssh/environment active in fresh non-interactive SSH sessions (Antigravity / VS Code Remote ready)'}</span>`;
    } else {
      banner.className = 'remote-env-banner is-warn';
      banner.innerHTML = `
        <span>${locale === 'zh-CN'
          ? '远端 sshd 未启用 PermitUserEnvironment yes，Antigravity / VS Code Remote 等非交互式会话暂未加载代理。'
          : 'Remote sshd has PermitUserEnvironment disabled, so Remote IDEs (Antigravity, VS Code Remote) did not load proxy env.'}</span>
        <div class="remote-env-actions">
          ${s.canConfigureSshd ? `<button type="button" class="btn btn-accent btn-sm" id="banner-enable-permit">${locale === 'zh-CN' ? '一键开启 PermitUserEnvironment' : 'Enable PermitUserEnvironment'}</button>` : ''}
          <button type="button" class="btn btn-surface btn-sm" id="banner-view-fix">${locale === 'zh-CN' ? '查看修复命令' : 'View Fix Command'}</button>
        </div>`;
      const enableBtn = $('#banner-enable-permit');
      if (enableBtn) enableBtn.onclick = () => enablePermitEnv(s);
      $('#banner-view-fix').onclick = () => openProxyModal('ide');
    }
  } else {
    banner.hidden = true;
  }
  $('#connect').className = `btn ${connected ? 'btn-danger' : 'btn-accent'}`;
  $('#connect').textContent = connected ? t().btnDisconnect : busy ? t().btnConnecting : t().btnConnect;
  $('#connect').disabled = busy;
  $('#diagnose').disabled = !connected;
  renderTraffic();
  renderLogs();
  updateDuration();
}

function updateDuration() {
  const s = current();
  const elapsed = s.state === 'connected' ? Math.floor((Date.now() - s.started) / 1000) : 0;
  $('#duration').textContent = [Math.floor(elapsed / 3600), Math.floor(elapsed / 60) % 60, elapsed % 60]
    .map(n => String(n).padStart(2, '0')).join(':');
}

function readConfig() {
  const s = current();
  const host = $('#proxy-host').value.trim();
  const lp = Number($('#proxy-port').value), rp = Number($('#remote-port').value);
  if (!/^[a-zA-Z0-9.:-]+$/.test(host) || !Number.isInteger(lp) || lp < 1 || lp > 65535 || !Number.isInteger(rp) || rp < 1024 || rp > 65535) {
    toast(locale === 'zh-CN' ? '请检查代理地址与端口范围 (远端 1024–65535)' : 'Check proxy host and port ranges (remote 1024–65535)');
    return false;
  }
  Object.assign(s, { proxy: host, local: lp, remote: rp, protocol: $('#protocol').value });
  return true;
}

function openInfo(title, html) {
  $('#info-title').textContent = title;
  $('#info-body').innerHTML = html;
  $('#info-dialog').showModal();
}

function enablePermitEnv(s) {
  s.permitUserEnv = 'enabled';
  log(s, locale === 'zh-CN'
    ? '已备份 sshd_config、开启 PermitUserEnvironment yes 并重载 sshd；新 SSH 会话代理校验通过（模拟）'
    : 'Backed up sshd_config, enabled PermitUserEnvironment yes, reloaded sshd, and verified in a fresh SSH session (simulated)');
  render();
  toast(locale === 'zh-CN'
    ? 'PermitUserEnvironment 已开启，请重载 Antigravity / VS Code Remote 远端窗口'
    : 'PermitUserEnvironment enabled — reload your Remote IDE window to apply');
}

function snippets(s) {
  const scheme = s.protocol === 'socks5' ? 'socks5h' : 'http';
  const url = `${scheme}://127.0.0.1:${s.remote}`;
  return {
    bash: `export http_proxy="${url}"\nexport https_proxy="${url}"\nexport all_proxy="${url}"\nexport no_proxy="${noProxy}"\nexport HTTP_PROXY="$http_proxy" HTTPS_PROXY="$https_proxy" NO_PROXY="$no_proxy"`,
    fish: `set -gx http_proxy "${url}"\nset -gx https_proxy "${url}"\nset -gx all_proxy "${url}"\nset -gx no_proxy "${noProxy}"`,
    tools: `# Git (one-off)\ngit -c http.proxy="${url}" clone https://github.com/jz35/Tunnel-Desk.git\n\n# pip / uv\npip install --proxy "${url}" torch\n\n# HuggingFace\nHTTPS_PROXY="${url}" huggingface-cli download meta-llama/Llama-3.2-1B`,
    docker: `# Docker build\ndocker build --network=host --build-arg HTTP_PROXY="${url}" --build-arg HTTPS_PROXY="${url}" --build-arg NO_PROXY="${noProxy}" .`,
    ide: `# 1. ~/.ssh/environment (managed automatically when syncRemoteEnv is on)\nhttp_proxy=${url}\nhttps_proxy=${url}\nHTTP_PROXY=${url}\nHTTPS_PROXY=${url}\nno_proxy=${noProxy}\n\n# 2. Container-safe sshd PermitUserEnvironment (auto root/sudo + pidfile/pkill reload)\nS=""; [ "$(id -u)" -ne 0 ] && S="sudo"; \\\n$S sshd -t && ($S systemctl reload sshd 2>/dev/null || $S kill -HUP "$(cat /run/sshd.pid 2>/dev/null)" || $S pkill -HUP -x sshd)`,
  };
}

$('#lang-toggle').onclick = () => {
  locale = locale === 'zh-CN' ? 'en-US' : 'zh-CN';
  applyLocale();
};

$('#servers').addEventListener('click', e => {
  const btn = e.target.closest('[data-id]');
  if (!btn) return;
  if (current().state === 'offline' && !readConfig()) return;
  selected = Number(btn.dataset.id);
  $('#detected-pills').hidden = true;
  render();
});

$('#connect').onclick = () => {
  const s = current();
  if (s.state === 'connected') {
    s.state = 'offline';
    s.channels = 0; s.rateDown = 0; s.rateUp = 0;
    log(s, locale === 'zh-CN' ? '已断开隧道并回收远端监听端口（模拟）' : 'Disconnected tunnel and released remote listener (simulated)', true);
    render();
    return;
  }
  if (!readConfig()) return;
  s.state = 'connecting';
  log(s, s.jump
    ? (locale === 'zh-CN' ? `正在通过跳板机 ${s.jump} 建立 direct-tcpip 通道（模拟）` : `Opening direct-tcpip channel via ${s.jump} (simulated)`)
    : (locale === 'zh-CN' ? '正在校验主机指纹并建立 SSH 连接（模拟）' : 'Verifying TOFU host key and connecting SSH (simulated)'));
  render();
  setTimeout(() => {
    s.state = 'connected';
    s.started = Date.now();
    s.channels = 2;
    s.rateDown = 640_000; s.rateUp = 92_000;
    s.history = [{ down: 320000, up: 48000 }, { down: 640000, up: 92000 }];
    log(s, locale === 'zh-CN' ? `反向转发已就绪：远端 127.0.0.1:${s.remote} → 本机 ${s.proxy}:${s.local}` : `Reverse forward active: remote 127.0.0.1:${s.remote} → local ${s.proxy}:${s.local}`);
    render();
  }, 950);
};

$('#detect-proxy').onclick = () => {
  const detected = [
    { label: 'Clash / Mihomo', host: '127.0.0.1', port: 7897, protocol: 'http' },
    { label: 'v2rayN SOCKS5', host: '127.0.0.1', port: 10808, protocol: 'socks5' },
    { label: 'Surge HTTP', host: '127.0.0.1', port: 6152, protocol: 'http' },
  ];
  const box = $('#detected-pills');
  box.hidden = false;
  box.innerHTML = detected.map((d, idx) => `<button type="button" class="proxy-pill mono" data-pidx="${idx}">${d.label} · ${d.port} (${d.protocol.toUpperCase()})</button>`).join('');
  box.querySelectorAll('[data-pidx]').forEach(btn => {
    btn.onclick = () => {
      const pick = detected[Number(btn.dataset.pidx)];
      if (current().state !== 'offline') return;
      $('#proxy-host').value = pick.host;
      $('#proxy-port').value = pick.port;
      $('#protocol').value = pick.protocol;
      readConfig();
      render();
      toast(`${pick.label} (${pick.port})`);
    };
  });
};

function openProxyModal(initialTab = 'bash') {
  if (!readConfig()) return;
  const s = current();
  const map = snippets(s);
  openInfo(t().proxyCommands, `
    <div class="tpl-tabs">
      <button type="button" class="${initialTab === 'bash' ? 'active' : ''}" data-tab="bash">Bash / Zsh</button>
      <button type="button" class="${initialTab === 'fish' ? 'active' : ''}" data-tab="fish">Fish</button>
      <button type="button" class="${initialTab === 'tools' ? 'active' : ''}" data-tab="tools">Git / pip / HF</button>
      <button type="button" class="${initialTab === 'docker' ? 'active' : ''}" data-tab="docker">Docker</button>
      <button type="button" class="${initialTab === 'ide' ? 'active' : ''}" data-tab="ide">Remote IDE</button>
    </div>
    <pre id="tpl-code">${esc(map[initialTab])}</pre>
    <button type="button" class="btn btn-surface btn-sm" id="copy-tpl">${esc(t().copyBtn)}</button>
  `);
  let activeTab = initialTab;
  $('#info-body').querySelectorAll('[data-tab]').forEach(btn => {
    btn.onclick = () => {
      activeTab = btn.dataset.tab;
      $('#info-body').querySelectorAll('[data-tab]').forEach(b => b.classList.toggle('active', b === btn));
      $('#tpl-code').textContent = map[activeTab];
    };
  });
  $('#copy-tpl').onclick = async () => {
    try { await navigator.clipboard.writeText(map[activeTab]); toast(t().copied); } catch { toast(t().copied); }
  };
}
$('#copy').onclick = () => openProxyModal('bash');

$('#diagnose').onclick = () => {
  const s = current();
  const permitOk = s.permitUserEnv === 'enabled';
  const proxyUrl = `${s.protocol === 'socks5' ? 'socks5h' : 'http'}://127.0.0.1:${s.remote}`;
  openInfo(t().diagnose, `
    <div class="check-row">✓ ${locale === 'zh-CN' ? '本机代理连通性' : 'Local Proxy Reachability'}: <span class="mono">${esc(s.proxy)}:${s.local}</span></div>
    <div class="check-row">✓ ${locale === 'zh-CN' ? 'GatewayPorts 安全检查' : 'GatewayPorts Loopback Check'}: <span class="mono">127.0.0.1:${s.remote} only</span></div>
    ${s.jump ? `<div class="check-row">✓ ProxyJump: <span class="mono">${esc(s.jump)}</span> (TOFU OK)</div>` : ''}
    <div class="check-row">✓ HTTPS Probe (python3 / curl): <span class="mono">HTTP 200 · 138ms</span></div>
    <div class="check-row">${permitOk ? '✓' : '!'} PermitUserEnvironment: <span class="mono">${permitOk ? 'yes' : 'no'}</span> · ${locale === 'zh-CN' ? '新会话代理' : 'Fresh Session Env'}: <span class="mono">${permitOk ? esc(proxyUrl) : (locale === 'zh-CN' ? '未加载' : 'missing')}</span></div>
    ${!permitOk && s.canConfigureSshd ? `<div style="margin-top:12px"><button type="button" class="btn btn-accent btn-sm" id="diag-enable-permit">${locale === 'zh-CN' ? '一键开启并验证' : 'Enable & Verify'}</button></div>` : ''}
  `);
  const diagBtn = $('#diag-enable-permit');
  if (diagBtn) {
    diagBtn.onclick = () => {
      enablePermitEnv(s);
      $('#info-dialog').close();
      $('#diagnose').click();
    };
  }
  log(s, locale === 'zh-CN' ? '远端诊断完成：回环监听与 HTTPS 链路正常（模拟）' : 'Remote diagnostics finished: loopback listener & HTTPS OK (simulated)');
};

$('#setup-key').onclick = () => {
  const s = current();
  if (s.state !== 'connected') return;
  s.auth = 'key';
  log(s, locale === 'zh-CN'
    ? `免密配置完成：已写入远端 authorized_keys，本机可用 ssh ${s.host}（模拟）`
    : `SSH key setup complete: installed authorized_keys and updated ~/.ssh/config for ${s.host} (simulated)`);
  render();
  toast(locale === 'zh-CN' ? 'Ed25519 私钥与 ~/.ssh/config 已配置完成（模拟）' : 'Ed25519 key & ~/.ssh/config configured (simulated)');
};

$('#test-proxy').onclick = () => {
  if (!readConfig()) return;
  const s = current();
  openInfo(t().testLocalProxy, `
    <div class="check-row">✓ ${esc(s.proxy)}:${s.local} (${s.protocol.toUpperCase()})</div>
    <div class="check-row">✓ ${locale === 'zh-CN' ? '端口响应正常，HTTPS 转发测试通过（模拟）' : 'Port open and HTTPS forwarding verified (simulated)'}</div>
  `);
};

$('#settings').onclick = () => {
  openInfo(t().settingsLabel, `
    <label><span>NO_PROXY</span><input id="no-proxy-input" value="${esc(noProxy)}" spellcheck="false"></label>
    <p style="color:var(--muted);font-size:12px;margin:10px 0 0">${locale === 'zh-CN' ? '逗号分隔内网域名或网段，会自动注入所有 Shell 与工具代理命令模板。' : 'Comma-separated hosts or CIDR ranges injected into all proxy command templates.'}</p>
    <div style="margin-top:12px"><button type="button" class="btn btn-surface btn-sm" id="save-noproxy">${locale === 'zh-CN' ? '应用 NO_PROXY' : 'Apply NO_PROXY'}</button></div>
  `);
  $('#save-noproxy').onclick = () => {
    noProxy = $('#no-proxy-input').value.trim() || 'localhost,127.0.0.1,::1';
    toast(`NO_PROXY = ${noProxy}`);
  };
};

$('#import-ssh').onclick = () => {
  const candidates = [
    { alias: 'h100-cluster', host: '10.88.1.12', port: 22, user: 'ai-lab', jump: 'ops@bastion.lab.edu:2222' },
    { alias: 'build-linux', host: '198.51.100.42', port: 2222, user: 'ci', jump: null },
  ];
  openInfo(t().importSsh, `
    <p style="margin-top:0">${locale === 'zh-CN' ? '已从 ~/.ssh/config（含 Include）解析出以下主机：' : 'Discovered hosts from ~/.ssh/config (including Include):'}</p>
    ${candidates.map((c, i) => `
      <label class="import-row" style="flex-direction:row">
        <input type="checkbox" checked data-imp="${i}">
        <div><strong>${esc(c.alias)}</strong>${c.jump ? ` <span class="proto-badge mono">Jump: ${esc(c.jump)}</span>` : ''}<small class="mono">${esc(c.user)}@${esc(c.host)}:${c.port}</small></div>
      </label>
    `).join('')}
    <div style="margin-top:14px"><button type="button" class="btn btn-accent btn-sm" id="confirm-import">${locale === 'zh-CN' ? '批量导入所选' : 'Import Selected'}</button></div>
  `);
  $('#confirm-import').onclick = () => {
    const checked = [...$('#info-body').querySelectorAll('[data-imp]:checked')].map(el => candidates[Number(el.dataset.imp)]);
    checked.forEach((c, idx) => {
      if (servers.some(s => s.host === c.host && s.port === c.port)) return;
      servers.push({
        id: Date.now() + idx, name: c.alias, host: c.host, user: c.user, port: c.port,
        auth: 'agent', jump: c.jump, state: 'offline', proxy: '127.0.0.1', local: 7897,
        remote: 17895 + servers.length, protocol: 'http', reconnect: true,
        started: 0, bytesDown: 0, bytesUp: 0, rateDown: 0, rateUp: 0, channels: 0, history: [], logs: [],
      });
    });
    $('#info-dialog').close();
    render();
    toast(locale === 'zh-CN' ? `已导入 ${checked.length} 台服务器` : `Imported ${checked.length} server(s)`);
  };
};

$('#reconnect').onchange = e => { current().reconnect = e.target.checked; };
$('#sync-remote-env').onchange = e => { current().syncRemoteEnv = e.target.checked; render(); };
$('#clear-logs').onclick = () => { current().logs = []; renderLogs(); };

function setAuth(value) {
  auth = value;
  document.querySelectorAll('[data-auth]').forEach(b => b.classList.toggle('active', b.dataset.auth === value));
  $('#key-field').hidden = value !== 'key';
}
$('#add').onclick = () => { $('#server-form').reset(); $('#jump-fields').hidden = true; setAuth('agent'); $('#server-dialog').showModal(); };
$('#use-jump').onchange = e => { $('#jump-fields').hidden = !e.target.checked; };
document.querySelectorAll('[data-auth]').forEach(b => { b.onclick = () => setAuth(b.dataset.auth); });
document.querySelectorAll('[data-close]').forEach(b => { b.onclick = () => b.closest('dialog').close(); });

$('#server-form').onsubmit = e => {
  e.preventDefault();
  const f = new FormData(e.target);
  const jumpHost = String(f.get('jumpHost') || '').trim();
  const jumpUser = String(f.get('jumpUser') || '').trim();
  const jumpPort = Number(f.get('jumpPort') || 22);
  const jump = f.get('useJump') && jumpHost && jumpUser ? `${jumpUser}@${jumpHost}:${jumpPort}` : null;
  const s = {
    id: Date.now(), name: String(f.get('name')).trim(), host: String(f.get('host')).trim(),
    user: String(f.get('user')).trim(), port: Number(f.get('port')), auth, jump,
    state: 'offline', proxy: '127.0.0.1', local: 7897, remote: 17892 + servers.length,
    protocol: 'http', reconnect: true, started: 0, bytesDown: 0, bytesUp: 0,
    rateDown: 0, rateUp: 0, channels: 0, history: [], logs: [],
  };
  servers.push(s);
  selected = s.id;
  $('#server-dialog').close();
  render();
  toast(locale === 'zh-CN' ? '服务器已添加到演示列表' : 'Server added to demo');
};

setInterval(() => {
  servers.forEach(s => {
    if (s.state !== 'connected') return;
    s.rateDown = Math.max(80_000, Math.round(s.rateDown + (Math.random() - 0.46) * 480_000));
    s.rateUp = Math.max(18_000, Math.round(s.rateUp + (Math.random() - 0.48) * 90_000));
    s.bytesDown += s.rateDown;
    s.bytesUp += s.rateUp;
    s.channels = Math.max(1, Math.min(8, s.channels + (Math.random() > 0.7 ? (Math.random() > 0.5 ? 1 : -1) : 0)));
    s.history.push({ down: s.rateDown, up: s.rateUp });
    if (s.history.length > 24) s.history.shift();
  });
  updateDuration();
  renderTraffic();
}, 1000);

log(servers[0], '已通过跳板机 ops@bastion.lab.edu:2222 建立 SSH 反向隧道（模拟）');
log(servers[0], '~/.ssh/environment 同步完成，新 SSH 会话代理校验通过（模拟）');
log(servers[1], '远端监听 127.0.0.1:17893 就绪，检测到 sshd 未开启 PermitUserEnvironment yes（模拟）', true);
applyLocale();
