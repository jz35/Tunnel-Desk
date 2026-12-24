import type { ConnectionState, ProbeOutcome } from '../types/contracts'

export type Locale = 'zh-CN' | 'en-US'
export type LocalePreference = 'system' | Locale

export interface Messages {
  common: {
    cancel: string
    close: string
    save: string
    saving: string
    copy: string
    edit: string
    delete: string
    retry: string
    resync: string
    yes: string
    no: string
    on: string
    off: string
    choose: string
  }
  boot: {
    closing: string
    shutdownFailed: string
    loading: string
    openInDesktop: string
    loadFailed: string
    subscribeFailed: string
  }
  topbar: {
    title: string
    badge: string
    disconnectAll: string
    disconnectedAll: string
    serverFallback: string
    closeNotice: string
    credentialUnavailable: string
    pendingCleanup: (count: number) => string
    refreshAfterSaveFailed: string
    cleanupPendingSuffix: string
  }
  sidebar: {
    servers: string
    connectedCount: (count: number) => string
    serverListAria: string
    addServer: string
    importSshConfig: string
    settings: string
    switchToLight: string
    switchToDark: string
    switchLanguage: string
    localeBadge: string
  }
  empty: {
    title: string
    description: string
    addServer: string
    importSshConfig: string
  }
  connection: {
    routeAria: string
    routeTitle: string
    remoteListen: string
    sshTunnel: string
    localProxy: string
    connect: string
    disconnect: string
    cancelConnect: string
    cancelReconnect: string
    proxyCommands: string
    remoteDiagnostics: string
    remoteTools: string
    healthHealthy: string
    healthStale: string
    healthDegraded: string
    healthChecking: string
    healthUnverified: string
    retryInSeconds: (seconds: number) => string
    sessionTitle: string
    authMethod: string
    authPrivateKey: string
    authPassword: string
    authAgent: string
    autoReconnect: string
    duration: string
    durationSeconds: (seconds: number) => string
    savedCredential: string
    forgetCredential: string
    localProxyHint: string
    testLocalProxy: string
    trafficTitle: string
    downloadRate: string
    uploadRate: string
    totalTraffic: string
    activeChannels: string
    trafficSparklineAria: string
    jumpHost: string
    viaJump: (target: string) => string
    syncRemoteEnv: string
    remoteEnvSynced: string
    remoteEnvEffective: string
    remoteEnvSyncFailed: string
    remoteEnvPermitWarning: string
    remoteEnvUnknownWarning: string
    remoteEnvEnableFix: string
    remoteEnvEnabledNotice: string
    remoteEnvEnabledPendingNotice: string
    remoteEnvViewFix: string
    setupSshKey: string
    settingUpSshKey: string
    keySetupReady: (alias: string) => string
    keySetupConflictWarning: string
    keySetupSuccessNotice: (alias: string, keyPath: string, switched: boolean) => string
  }
  activity: {
    title: string
    clear: string
    empty: string
    diagnosticMarker: string
    attemptSuffix: (attempt: number) => string
  }
  serverEditor: {
    addTitle: string
    editTitle: string
    nameLabel: string
    connectionConfigLegend: string
    sshHost: string
    sshHostPlaceholder: string
    sshPort: string
    username: string
    authMethod: string
    privateKeyPath: string
    localProxyHost: string
    localProxyPort: string
    proxyProtocol: string
    remotePort: string
    autoReconnect: string
    credential: string
    keepSaved: string
    dontSave: string
    replaceSaved: string
    saveToKeychain: string
    forgetSaved: string
    sshPassword: string
    keyPassphrase: string
    activeEditNote: string
    saveButton: string
    enterCredentialError: string
    agentHint: string
    saveFailedFallback: string
    chooseKeyError: string
    chooseKeyTitle: string
    savedNotice: string
    detectProxies: string
    detectingProxies: string
    noProxiesFound: string
    detectFailedFallback: string
    enableJumpHost: string
    jumpHost: string
    jumpPort: string
    jumpUsername: string
    jumpAuthMethod: string
    jumpKeyPath: string
    jumpHint: string
    chooseJumpKeyTitle: string
    syncRemoteEnv: string
    syncRemoteEnvHint: string
    autoSetupSshKey: string
    autoSetupSshKeyHint: string
  }
  credentialDialog: {
    title: (name: string) => string
    saveToKeychain: string
    submitting: string
    savedNotice: string
  }
  confirmDialog: {
    deleteTitle: string
    forgetTitle: string
    deleteMessage: (name: string) => string
    forgetMessage: (name: string) => string
    confirmDelete: string
    confirmForget: string
    deletedNotice: string
    forgottenNotice: string
  }
  hostKey: {
    changedTitle: string
    confirmTitle: string
    warning: string
    server: string
    algorithm: string
    oldFingerprint: string
    newFingerprint: string
    fingerprint: string
    expiresAt: string
    reject: string
    replaceTrusted: string
    acceptOnce: string
    acceptAndRemember: string
    confirmFailedFallback: string
  }
  diagnostics: {
    localTitle: string
    remoteTitle: string
    localDesc: string
    remoteDesc: string
    checking: string
    localTcp: string
    reachable: string
    unreachable: string
    status: string
    preparing: string
    target: string
    result: string
    elapsed: string
    cancel: string
    start: string
    probeFailedFallback: string
    cancelFailedFallback: string
    phases: Record<'queued' | 'running' | 'finished', string>
    remoteEnvSection: string
    envFileLabel: string
    envFileManaged: string
    envFilePresent: string
    envFileMissing: string
    permitUserEnvLabel: string
    usePamLabel: string
    sessionProxyLabel: string
    sessionProxyEffective: (value: string) => string
    sessionProxyMissing: string
    sshdStateEnabled: string
    sshdStateDisabled: string
    sshdStateUnknown: string
    permitUserEnvWarning: string
    permitUserEnvUnknownWarning: string
    enableSshdFix: string
    enablingSshdFix: string
    enabledSshdFixNotice: string
    reloadIdeHint: string
    copySshdFix: string
    copiedFixNotice: string
  }
  proxyCommands: {
    title: string
    description: string
    generating: string
    tabBash: string
    tabFish: string
    tabTools: string
    tabIde: string
    ideHint: string
    enable: string
    check: string
    clear: string
    gitCommand: string
    pipCommand: string
    dockerHint: string
    huggingfaceHint: string
    sshEnvEnable: string
    sshEnvClear: string
    sshdPermitEnvCommand: string
    noProxyNote: (list: string) => string
    copyAria: (label: string) => string
    copiedNotice: string
    copyFailedError: string
    generateFailedFallback: string
  }
  settings: {
    title: string
    legend: string
    language: string
    languageSystem: string
    languageZh: string
    languageEn: string
    defaultProxyHost: string
    defaultProxyPort: string
    defaultProxyProtocol: string
    diagnosticUrl: string
    noProxy: string
    noProxyPlaceholder: string
    noProxyHint: string
    saveButton: string
    saveFailedFallback: string
    savedNotice: string
  }
  sshImport: {
    title: string
    description: string
    customPath: string
    customPathPlaceholder: string
    rescan: string
    scanning: string
    empty: string
    alreadyAdded: string
    jumpBadge: (jump: string) => string
    fallbackUsername: string
    fallbackUsernamePlaceholder: string
    useAgentFallback: string
    startingRemotePort: string
    selectAll: string
    clearSelection: string
    importSelected: (count: number) => string
    importing: string
    missingUsernameError: (alias: string) => string
    portRangeError: string
    importedNotice: (count: number) => string
    partialError: (succeeded: number, failed: number, firstError: string) => string
    scanFailedFallback: string
  }
  remoteTools: {
    title: string
    description: string
    inspecting: string
    inspectFailed: string
    rescan: string
    rootLabel: string
    sudoLabel: string
    nonRootLabel: string
    proxyLabel: (url: string) => string
    installedBadge: string
    notInstalledBadge: string
    requiresHint: (dep: string) => string
    autoDepHint: string
    needsPrivilegeHint: string
    noPackageManagerHint: string
    unsupportedPlatformHint: string
    previewSummary: string
    installSelected: (count: number) => string
    installing: string
    cancelInstall: string
    progressTitle: string
    logsTitle: string
    completedNotice: string
    cancelledNotice: string
    failedNotice: (reason: string) => string
    categories: {
      essentials: string
      ai: string
      ml: string
    }
    tools: {
      git: { name: string; description: string }
      tmux: { name: string; description: string }
      node: { name: string; description: string }
      codex: { name: string; description: string }
      uv: { name: string; description: string }
      miniconda: { name: string; description: string }
    }
    stepStates: {
      pending: string
      running: string
      succeeded: string
      failed: string
      skipped: string
      cancelled: string
    }
  }
  validation: {
    missingServerFields: string
    missingKeyPath: string
    missingJumpFields: string
    missingJumpKeyPath: string
    missingProxyHost: string
    missingDefaultProxyHost: string
    invalidDiagnosticUrl: string
    invalidDiagnosticUrlRules: string
    invalidNoProxy: string
    portRange: (label: string, min: number) => string
    portLabels: {
      sshPort: string
      jumpSshPort: string
      localProxyPort: string
      remotePort: string
      defaultProxyPort: string
    }
  }
  states: Record<ConnectionState, string>
  outcomes: Record<ProbeOutcome, string>
  failures: Record<string, string>
  failureFallback: string
  errors: Record<string, string>
  errorFallback: string
  cleanup: {
    localIncomplete: string
    remoteUnconfirmed: string
  }
}

export const messages: Record<Locale, Messages> = {
  'zh-CN': {
    common: {
      cancel: '取消',
      close: '关闭',
      save: '保存',
      saving: '正在保存…',
      copy: '复制',
      edit: '编辑',
      delete: '删除',
      retry: '重试',
      resync: '重新同步',
      yes: '有',
      no: '无',
      on: '开启',
      off: '关闭',
      choose: '选择',
    },
    boot: {
      closing: '正在关闭隧道和本地数据…',
      shutdownFailed: '部分资源仍在清理。请稍后再次从托盘退出。',
      loading: '正在加载服务器…',
      openInDesktop: '请在 TunnelDesk 桌面窗口中打开。开发时运行 npm run tauri:dev。',
      loadFailed: '无法加载桌面数据，请重试。',
      subscribeFailed: '无法订阅桌面事件，请重试。',
    },
    topbar: {
      title: 'SSH 反向转发',
      badge: 'Reverse Tunnel',
      disconnectAll: '断开全部',
      disconnectedAll: '已断开全部连接。',
      serverFallback: '服务器',
      closeNotice: '关闭提示',
      credentialUnavailable: '系统凭据库不可用。',
      pendingCleanup: count => `有 ${count} 条凭据等待清理。`,
      refreshAfterSaveFailed: '操作已保存，但界面刷新失败。请重试同步。',
      cleanupPendingSuffix: ' 系统凭据清理待处理。',
    },
    sidebar: {
      servers: '服务器',
      connectedCount: count => `已连接 ${count} 台`,
      serverListAria: '服务器列表',
      addServer: '添加服务器',
      importSshConfig: '导入 SSH 配置',
      settings: '偏好设置',
      switchToLight: '切换到浅色主题',
      switchToDark: '切换到深色主题',
      switchLanguage: 'Switch to English',
      localeBadge: 'EN',
    },
    empty: {
      title: '添加第一台服务器',
      description: '通过 SSH 反向隧道，将远端服务器的代理请求安全转发到这台电脑。',
      addServer: '添加服务器',
      importSshConfig: '从 ~/.ssh/config 导入',
    },
    connection: {
      routeAria: '隧道路径',
      routeTitle: '连接路径',
      remoteListen: '远端监听',
      sshTunnel: 'SSH 隧道',
      localProxy: '本机代理',
      connect: '连接服务器',
      disconnect: '断开连接',
      cancelConnect: '取消连接',
      cancelReconnect: '取消重连',
      proxyCommands: '代理命令',
      remoteDiagnostics: '远端诊断',
      remoteTools: '工具箱',
      healthHealthy: '代理可用',
      healthStale: '代理诊断已过期',
      healthDegraded: '代理检查异常',
      healthChecking: '正在检查代理',
      healthUnverified: '代理未验证',
      retryInSeconds: seconds => `预计 ${seconds} 秒后重连`,
      sessionTitle: '会话',
      authMethod: '认证方式',
      authPrivateKey: 'SSH 私钥',
      authPassword: '密码',
      authAgent: '系统 SSH Agent',
      autoReconnect: '自动重连',
      duration: '连接时长',
      durationSeconds: seconds => `${seconds} 秒`,
      savedCredential: '已保存凭据',
      forgetCredential: '移除已保存凭据',
      localProxyHint: '检查本机代理端口连通性与 HTTPS 请求转发。',
      testLocalProxy: '测试本机代理',
      trafficTitle: '实时流量',
      downloadRate: '下行速率',
      uploadRate: '上行速率',
      totalTraffic: '累计流量',
      activeChannels: '活跃通道',
      trafficSparklineAria: '隧道实时吞吐趋势图',
      jumpHost: '跳板机',
      viaJump: target => `经 ${target}`,
      syncRemoteEnv: '同步 ~/.ssh/environment',
      remoteEnvSynced: '已同步代理到远端 ~/.ssh/environment（适配 Remote IDE / 非交互式 SSH）。',
      remoteEnvEffective: '已验证新 SSH 非交互式会话自动加载代理（适配 Antigravity / VS Code Remote）。',
      remoteEnvSyncFailed: '同步远端 ~/.ssh/environment 失败，非交互式 SSH 可能无法读取代理。',
      remoteEnvPermitWarning: '远端 sshd 未启用 PermitUserEnvironment yes，Antigravity / VS Code Remote 等非交互式会话暂未加载代理。',
      remoteEnvUnknownWarning: '无法确认远端 sshd 是否启用 PermitUserEnvironment，且新会话未读到代理变量，Remote IDE 可能无法联网。',
      remoteEnvEnableFix: '一键开启 PermitUserEnvironment',
      remoteEnvEnabledNotice: '已开启 PermitUserEnvironment yes 并重载 sshd，新 SSH 会话代理已生效。请重载或重连 Antigravity / VS Code Remote 远端窗口以刷新远端进程环境。',
      remoteEnvEnabledPendingNotice: '已开启 PermitUserEnvironment yes 并重载 sshd，但新会话暂未读到对应端口代理，请检查 ~/.ssh/environment 或重新连接。',
      remoteEnvViewFix: '查看修复命令',
      setupSshKey: '配置免密私钥 & SSH Config',
      settingUpSshKey: '正在配置免密登录…',
      keySetupReady: alias => `已配置免密登录 · 本机可用 ssh ${alias}`,
      keySetupConflictWarning: '检测到 ~/.ssh/config 中存在同端口 RemoteForward，若同时使用请移除重复项避免端口冲突。',
      keySetupSuccessNotice: (alias, keyPath, switched) =>
        `免密配置完成：公钥已写入远端，本机 SSH 别名「${alias}」（私钥：${keyPath}）${switched ? '，已切换为私钥认证' : ''}。`,
    },
    activity: {
      title: '最近活动',
      clear: '清空显示',
      empty: '暂无活动记录。连接服务器或运行代理诊断后，状态变更将显示在此处。',
      diagnosticMarker: '诊断',
      attemptSuffix: attempt => ` · 第 ${attempt} 次尝试`,
    },
    serverEditor: {
      addTitle: '添加服务器',
      editTitle: '编辑服务器',
      nameLabel: '服务器名称',
      connectionConfigLegend: '连接配置',
      sshHost: 'SSH 地址',
      sshHostPlaceholder: '主机名或 IP',
      sshPort: 'SSH 端口',
      username: '用户名',
      authMethod: '认证方式',
      privateKeyPath: '私钥路径',
      localProxyHost: '本机代理地址',
      localProxyPort: '本机代理端口',
      proxyProtocol: '代理协议',
      remotePort: '远端监听端口',
      autoReconnect: '自动重连',
      credential: '凭据',
      keepSaved: '保留已保存凭据',
      dontSave: '不保存凭据',
      replaceSaved: '替换已保存凭据',
      saveToKeychain: '保存到系统凭据库',
      forgetSaved: '移除已保存凭据',
      sshPassword: 'SSH 密码',
      keyPassphrase: '私钥口令',
      activeEditNote: '连接期间仅可修改名称。',
      saveButton: '保存服务器',
      enterCredentialError: '请输入要保存的凭据。',
      agentHint: '将通过本机 SSH_AUTH_SOCK（macOS/Linux）或 OpenSSH Agent（Windows）免密认证。',
      saveFailedFallback: '保存失败，请检查输入。',
      chooseKeyError: '无法打开文件选择器。你也可以直接填写私钥路径。',
      chooseKeyTitle: '选择 SSH 私钥',
      savedNotice: '服务器配置已保存。',
      detectProxies: '自动探测本机代理',
      detectingProxies: '探测中…',
      noProxiesFound: '未在常见回环端口探测到代理，请手动填写端口。',
      detectFailedFallback: '本机代理探测失败。',
      enableJumpHost: '通过跳板机连接 (ProxyJump)',
      jumpHost: '跳板机地址',
      jumpPort: '跳板机端口',
      jumpUsername: '跳板机用户名',
      jumpAuthMethod: '跳板机认证方式',
      jumpKeyPath: '跳板机私钥路径',
      jumpHint: '跳板机支持系统 ssh-agent 或无口令私钥，适合堡垒机与内网多跳场景。',
      chooseJumpKeyTitle: '选择跳板机 SSH 私钥',
      syncRemoteEnv: '同步代理到远端 ~/.ssh/environment（适配 Remote IDE / 非交互式 SSH）',
      syncRemoteEnvHint: '连接成功时写入受控代理块，断开时自动清理，防止残留死端口。需远端 sshd 开启 PermitUserEnvironment yes。',
      autoSetupSshKey: '首次密码连接成功后自动配置免密公钥与本机 ~/.ssh/config',
      autoSetupSshKeyHint: '私钥仅保存在本机 ~/.ssh/，仅将 .pub 公钥写入远端 authorized_keys，并更新本机 ~/.ssh/config 与认证方式。',
    },
    credentialDialog: {
      title: name => `连接 ${name}`,
      saveToKeychain: '保存到系统凭据库',
      submitting: '正在提交…',
      savedNotice: '凭据已保存。',
    },
    confirmDialog: {
      deleteTitle: '删除服务器',
      forgetTitle: '移除已保存凭据',
      deleteMessage: name => `将删除「${name}」的配置和已保存凭据，并先断开该服务器的活动隧道。`,
      forgetMessage: name => `下次连接「${name}」时，可能需要重新输入凭据。`,
      confirmDelete: '确认删除',
      confirmForget: '确认移除',
      deletedNotice: '已删除服务器。',
      forgottenNotice: '已移除保存的凭据。',
    },
    hostKey: {
      changedTitle: '服务器主机指纹已变更',
      confirmTitle: '确认服务器主机指纹',
      warning: '请先从可信渠道核对指纹。确认后才会向服务器提交登录凭据。',
      server: '服务器',
      algorithm: '算法',
      oldFingerprint: '旧指纹',
      newFingerprint: '新指纹',
      fingerprint: '指纹',
      expiresAt: '确认截止',
      reject: '拒绝',
      replaceTrusted: '替换已保存指纹',
      acceptOnce: '仅本次信任',
      acceptAndRemember: '保存并信任',
      confirmFailedFallback: '无法处理这次指纹确认。',
    },
    diagnostics: {
      localTitle: '本机代理诊断',
      remoteTitle: '远端代理诊断',
      localDesc: '分别检查本机端口和 HTTPS 请求。',
      remoteDesc: '从远端的回环监听端口发起 HTTPS 请求。',
      checking: '检查中…',
      localTcp: '本机 TCP',
      reachable: '可达',
      unreachable: '不可达',
      status: '诊断状态',
      preparing: '准备中',
      target: '目标',
      result: '结果',
      elapsed: '耗时',
      cancel: '取消诊断',
      start: '开始检查',
      probeFailedFallback: '无法完成本次代理检查。',
      cancelFailedFallback: '取消诊断失败。',
      phases: {
        queued: '正在排队',
        running: '检查中',
        finished: '检查完成',
      },
      remoteEnvSection: '非交互式 SSH / Remote IDE 环境检查',
      envFileLabel: '~/.ssh/environment',
      envFileManaged: '已包含 TunnelDesk 受控代理',
      envFilePresent: '文件存在（未受控）',
      envFileMissing: '未创建',
      permitUserEnvLabel: 'PermitUserEnvironment',
      usePamLabel: 'UsePAM',
      sessionProxyLabel: '非交互式会话代理',
      sessionProxyEffective: value => `已生效（${value}）`,
      sessionProxyMissing: '未生效（非交互式会话未读到代理变量）',
      sshdStateEnabled: '已开启 (yes)',
      sshdStateDisabled: '未开启 (no)',
      sshdStateUnknown: '无法确认（无权限读取 sshd_config）',
      permitUserEnvWarning: '检测到 sshd 未开启 PermitUserEnvironment yes，Antigravity / VS Code Remote 等非交互式会话将无法读取 ~/.ssh/environment。',
      permitUserEnvUnknownWarning: '无法读取 sshd_config 且新会话未加载代理变量，Antigravity / VS Code Remote 等非交互式会话可能无法走代理。',
      enableSshdFix: '一键开启并验证',
      enablingSshdFix: '正在开启并重载 sshd…',
      enabledSshdFixNotice: '已开启 PermitUserEnvironment yes 并重载 sshd。请重载或重连 Antigravity / VS Code Remote 远端窗口，使远端服务继承新代理。',
      reloadIdeHint: '提示：修改 sshd_config 后，已驻留的 Antigravity / VS Code Remote 远端进程仍持有旧环境，请重载或重连远端窗口。',
      copySshdFix: '复制安全修复命令（备份 + sshd -t 校验）',
      copiedFixNotice: '已复制 sshd_config 修复命令到剪贴板。',
    },
    proxyCommands: {
      title: '远端代理命令',
      description: '在远端终端中执行，仅作用于当前会话及其子进程。清理不会恢复先前的自定义值。',
      generating: '正在生成…',
      tabBash: 'Bash / Zsh',
      tabFish: 'Fish',
      tabTools: 'Git 与常用工具',
      tabIde: 'Remote IDE',
      ideHint: '适用于 Antigravity / VS Code Remote / Cursor 等非交互式 SSH 会话（不会加载 ~/.bashrc）。',
      enable: '启用代理',
      check: '检查代理',
      clear: '清理变量',
      gitCommand: 'Git 单次代理',
      pipCommand: 'Pip 临时代理',
      dockerHint: 'Docker Build 代理',
      huggingfaceHint: 'Hugging Face 下载',
      sshEnvEnable: '写入 ~/.ssh/environment',
      sshEnvClear: '清理 ~/.ssh/environment',
      sshdPermitEnvCommand: '开启 sshd PermitUserEnvironment（含备份与校验）',
      noProxyNote: list => `当前 NO_PROXY 白名单：${list}`,
      copyAria: label => `复制${label}`,
      copiedNotice: '已复制到剪贴板。',
      copyFailedError: '无法写入剪贴板，请选中命令手动复制。',
      generateFailedFallback: '无法生成代理命令。',
    },
    settings: {
      title: '偏好设置',
      legend: '默认代理与诊断',
      language: '界面语言',
      languageSystem: '跟随系统',
      languageZh: '简体中文',
      languageEn: 'English',
      defaultProxyHost: '默认代理地址',
      defaultProxyPort: '默认代理端口',
      defaultProxyProtocol: '默认代理协议',
      diagnosticUrl: 'HTTPS 诊断目标',
      noProxy: 'NO_PROXY 白名单',
      noProxyPlaceholder: 'localhost,127.0.0.1,::1,*.internal',
      noProxyHint: '逗号分隔不走代理的地址（如内网镜像源、局域网网段）。',
      saveButton: '保存偏好',
      saveFailedFallback: '保存偏好失败。',
      savedNotice: '偏好已保存。',
    },
    sshImport: {
      title: '从 ~/.ssh/config 导入',
      description: '扫描本机 OpenSSH 配置（支持 Include 与 Host * 默认值），勾选后批量创建服务器配置。',
      customPath: '配置文件路径（留空则读取默认 ~/.ssh/config）',
      customPathPlaceholder: '默认 ~/.ssh/config',
      rescan: '重新扫描',
      scanning: '扫描中…',
      empty: '未在指定配置中发现可导入的 SSH 主机条目。',
      alreadyAdded: '已存在',
      jumpBadge: jump => `跳板机: ${jump}`,
      fallbackUsername: '默认用户名（配置缺少 User 时使用）',
      fallbackUsernamePlaceholder: '例如 ubuntu / root',
      useAgentFallback: '未指定 IdentityFile 时使用系统 SSH Agent',
      startingRemotePort: '起始远端端口（按勾选顺序递增）',
      selectAll: '全选未导入',
      clearSelection: '清空勾选',
      importSelected: count => `导入所选 (${count})`,
      importing: '正在导入…',
      missingUsernameError: alias => `主机「${alias}」未配置 User，请填写默认用户名。`,
      portRangeError: '起始远端端口会导致部分服务器端口超出 1024–65535 范围。',
      importedNotice: count => `已成功导入 ${count} 台服务器。`,
      partialError: (succeeded, failed, firstError) => `已导入 ${succeeded} 台，${failed} 台失败：${firstError}`,
      scanFailedFallback: '读取 SSH 配置文件失败。',
    },
    validation: {
      missingServerFields: '请填写服务器名称、地址和用户名。',
      missingKeyPath: '请选择或填写 SSH 私钥路径。',
      missingJumpFields: '请填写跳板机地址和用户名。',
      missingJumpKeyPath: '请选择或填写跳板机 SSH 私钥路径。',
      missingProxyHost: '请填写本机代理地址。',
      missingDefaultProxyHost: '请填写默认代理地址。',
      invalidDiagnosticUrl: '请输入有效的 HTTPS 诊断地址。',
      invalidDiagnosticUrlRules: '诊断地址必须使用 HTTPS，且不能包含登录信息或片段。',
      invalidNoProxy: 'NO_PROXY 仅允许主机名、IP/CIDR、通配符和逗号分隔。',
      portRange: (label, min) => `${label}须在 ${min}–65535 之间。`,
      portLabels: {
        sshPort: 'SSH 端口',
        jumpSshPort: '跳板机 SSH 端口',
        localProxyPort: '本机代理端口',
        remotePort: '远端监听端口',
        defaultProxyPort: '默认代理端口',
      },
    },
    remoteTools: {
      title: '远端工具箱',
      description: '通过当前 SSH 反向隧道代理，按需探测并安装常用开发与深度学习工具。不会在连接时自动修改远端环境。',
      inspecting: '正在探测远端环境…',
      inspectFailed: '无法探测远端工具环境。',
      rescan: '重新探测',
      rootLabel: 'root',
      sudoLabel: '免密 sudo',
      nonRootLabel: '非 root',
      proxyLabel: url => `代理 ${url}`,
      installedBadge: '已安装',
      notInstalledBadge: '未安装',
      requiresHint: dep => `依赖 ${dep}`,
      autoDepHint: '勾选时将自动一并安装缺失依赖。',
      needsPrivilegeHint: '需要 root 或免密 sudo 权限',
      noPackageManagerHint: '未检测到可用的系统包管理器',
      unsupportedPlatformHint: '当前系统或架构暂不支持自动安装',
      previewSummary: '预览将执行的命令',
      installSelected: count => `安装已选 (${count})`,
      installing: '正在安装…',
      cancelInstall: '取消安装',
      progressTitle: '安装进度',
      logsTitle: '实时日志',
      completedNotice: '所选工具安装完成，已刷新环境状态。',
      cancelledNotice: '安装已取消。',
      failedNotice: reason => `安装中止：${reason}`,
      categories: {
        essentials: '基础环境',
        ai: 'AI Coding CLI',
        ml: '深度学习与 Python',
      },
      tools: {
        git: { name: 'Git', description: '版本控制工具（通过系统包管理器安装）。' },
        tmux: { name: 'tmux', description: '终端复用工具，适合 GPU 训练后台保活。' },
        node: { name: 'Node.js (LTS)', description: '官方 v22 LTS 运行时与 npm（Codex CLI 前置依赖）。' },
        codex: { name: 'Codex CLI', description: 'OpenAI Codex 命令行工具（@openai/codex），优先链接至 /usr/local/bin。' },
        uv: { name: 'uv', description: 'Astral 极速 Python 包与虚拟环境管理器（免 root）。' },
        miniconda: { name: 'Miniconda', description: '轻量级 Conda 发行版，静默安装至 ~/miniconda3。' },
      },
      stepStates: {
        pending: '等待中',
        running: '安装中',
        succeeded: '已完成',
        failed: '失败',
        skipped: '已跳过',
        cancelled: '已取消',
      },
    },
    states: {
      disconnected: '未连接',
      checkingProxy: '检查本机代理',
      connecting: '连接 SSH',
      awaitingHostKey: '等待确认指纹',
      authenticating: '验证登录凭据',
      openingForward: '建立反向转发',
      connected: '隧道已连接',
      waitingRetry: '等待重连',
      disconnecting: '正在断开',
      cleaningUp: '正在清理',
      failed: '连接失败',
    },
    outcomes: {
      success: '目标可达',
      redirect: '目标返回重定向',
      targetRejected: '目标站点拒绝请求',
      targetError: '目标站点返回错误',
      proxyUnavailable: '本机代理不可达',
      networkOrProxy: '网络或代理协商失败',
      tlsFailure: 'TLS 验证失败',
      timedOut: '检查超时',
      toolUnavailable: '缺少 curl 和 python3，代理未验证',
      execUnavailable: '无法执行远端检查，代理未验证',
      invalidOutput: '诊断输出异常',
      cancelled: '诊断已取消',
    },
    failures: {
      proxyUnavailable: '无法连接本机代理。请检查代理是否运行，以及端口是否正确。',
      sshNetwork: 'SSH 网络中断或不可达。',
      sshConnection: 'SSH 握手失败。',
      sshTimeout: 'SSH 操作超时。',
      sshAuthentication: 'SSH 认证失败。请核对密码、私钥和服务器支持的登录方式。',
      agentUnavailable: '无法连接系统 SSH Agent 或其中没有可用密钥。请确认 ssh-agent 已运行并已添加密钥（ssh-add）。',
      credentialMissing: '需要本次连接的密码或私钥口令。',
      credentialUnavailable: '系统凭据库不可用。',
      credentialAccessDenied: '系统凭据库拒绝访问。',
      privateKeyInvalid: '无法读取私钥，请核对路径、格式和口令。',
      hostKeyRejected: '主机指纹未获信任。',
      hostKeyChanged: '主机公钥已变更，请从可信渠道核对指纹。',
      hostKeyConfirmationRequired: '请重新发起连接并确认主机指纹。',
      hostKeyConfirmationExpired: '指纹确认已过期。',
      forwardRequestRejected: '服务端拒绝反向转发。请检查远端端口和 SSH 转发策略。',
      listenerUnverified: 'SSH 服务端接受了转发，但未查到对应的远端监听，已停止连接。',
      listenerToolUnavailable: '远端 SSH 会话找不到可用的 ss 或 netstat，且无法读取 /proc/net/tcp。请检查服务器环境与 PATH。',
      listenerExecUnavailable: '无法通过 SSH 执行远端监听检查。请检查账号的远程命令权限和登录 shell。',
      listenerCheckTimedOut: '远端监听检查超时。请检查服务器响应后重试。',
      listenerOutputInvalid: '远端监听检查命令失败或返回了无法识别的输出。请检查 ss 或 netstat 的版本和输出。',
      listenerPortInUse: '远端监听端口已有 TCP 服务使用。请在 TunnelDesk 中改用空闲的远端监听端口。',
      listenerAddressMismatch: '远端实际监听了 127.0.0.1 以外的地址，已停止连接。请检查服务器的 SSH 监听绑定设置（如 GatewayPorts）。',
      transportLost: 'SSH 会话已中断。',
      cleanupIncomplete: '尚未确认 SSH 资源清理。',
    },
    failureFallback: '连接操作失败。',
    errors: {
      revisionConflict: '配置已更新，请核对新配置后重新提交。',
      credentialMissing: '本次连接需要密码或私钥口令。',
      agentUnavailable: '系统 SSH Agent 不可用或未加载密钥。',
      credentialUnavailable: '系统凭据库不可用。',
      credentialAccessDenied: '系统凭据库拒绝访问。',
      credentialDecisionRequired: '修改登录身份时，请明确替换或移除原凭据。',
      dataDirectoryInUse: '数据目录正在被另一个 TunnelDesk 窗口使用。',
      storage: '无法访问本地数据。',
      notFound: '该条目已不存在。',
      appClosing: '应用正在关闭。',
      connectionActive: '请先断开该服务器，再修改连接设置或凭据。',
      staleOperation: '该连接操作已结束或已变化，请刷新后重试。',
      hostKeyConfirmationExpired: '主机指纹确认已过期，请重新连接。',
      diagnosticBusy: '已有诊断正在运行。',
      toolInstallBusy: '当前服务器已有工具安装任务正在运行。',
      cleanupIncomplete: '尚未确认连接清理。请稍后重试。',
      validation: '输入不符合要求，请检查地址、端口或凭据长度。',
      listenerExecUnavailable: '远端 SSH 命令执行失败，请检查权限或稍后重试。',
      listenerOutputInvalid: '远端命令返回了异常输出，已自动回滚变更。',
      listenerCheckTimedOut: '远端命令执行超时，请稍后重试。',
      sshTimeout: '远端 SSH 操作超时，请检查连接状态后重试。',
    },
    errorFallback: '操作失败，请重试。',
    cleanup: {
      localIncomplete: '尚未确认本地隧道资源清理。',
      remoteUnconfirmed: '连接已结束，远端监听释放尚未确认。',
    },
  },
  'en-US': {
    common: {
      cancel: 'Cancel',
      close: 'Close',
      save: 'Save',
      saving: 'Saving…',
      copy: 'Copy',
      edit: 'Edit',
      delete: 'Delete',
      retry: 'Retry',
      resync: 'Resync',
      yes: 'Yes',
      no: 'No',
      on: 'On',
      off: 'Off',
      choose: 'Browse',
    },
    boot: {
      closing: 'Closing tunnels and local storage…',
      shutdownFailed: 'Some resources are still cleaning up. Please quit again from the tray shortly.',
      loading: 'Loading servers…',
      openInDesktop: 'Please open inside the TunnelDesk desktop window. Run npm run tauri:dev for development.',
      loadFailed: 'Unable to load desktop data. Please try again.',
      subscribeFailed: 'Unable to subscribe to desktop events. Please try again.',
    },
    topbar: {
      title: 'SSH Reverse Forwarding',
      badge: 'Reverse Tunnel',
      disconnectAll: 'Disconnect All',
      disconnectedAll: 'Disconnected all active tunnels.',
      serverFallback: 'Server',
      closeNotice: 'Dismiss notice',
      credentialUnavailable: 'System credential store is unavailable.',
      pendingCleanup: count => `${count} credential cleanup job(s) pending.`,
      refreshAfterSaveFailed: 'Saved changes, but failed to refresh the UI. Please resync.',
      cleanupPendingSuffix: ' System credential cleanup is pending.',
    },
    sidebar: {
      servers: 'Servers',
      connectedCount: count => `${count} connected`,
      serverListAria: 'Server list',
      addServer: 'Add Server',
      importSshConfig: 'Import SSH Config',
      settings: 'Settings',
      switchToLight: 'Switch to light theme',
      switchToDark: 'Switch to dark theme',
      switchLanguage: '切换到简体中文',
      localeBadge: '中',
    },
    empty: {
      title: 'Add your first server',
      description: 'Safely share your local proxy with remote Linux servers over an SSH reverse tunnel.',
      addServer: 'Add Server',
      importSshConfig: 'Import ~/.ssh/config',
    },
    connection: {
      routeAria: 'Tunnel Route',
      routeTitle: 'Tunnel Path',
      remoteListen: 'Remote Listener',
      sshTunnel: 'SSH Tunnel',
      localProxy: 'Local Proxy',
      connect: 'Connect',
      disconnect: 'Disconnect',
      cancelConnect: 'Cancel Connection',
      cancelReconnect: 'Cancel Retry',
      proxyCommands: 'Proxy Commands',
      remoteDiagnostics: 'Remote Diagnostics',
      remoteTools: 'Toolkit',
      healthHealthy: 'Proxy Healthy',
      healthStale: 'Diagnostics Stale',
      healthDegraded: 'Proxy Degraded',
      healthChecking: 'Checking Proxy',
      healthUnverified: 'Proxy Unverified',
      retryInSeconds: seconds => `Retrying in ${seconds}s`,
      sessionTitle: 'Session',
      authMethod: 'Authentication',
      authPrivateKey: 'SSH Private Key',
      authPassword: 'Password',
      authAgent: 'System SSH Agent',
      autoReconnect: 'Auto-Reconnect',
      duration: 'Uptime',
      durationSeconds: seconds => `${seconds}s`,
      savedCredential: 'Saved Credential',
      forgetCredential: 'Forget Saved Credential',
      localProxyHint: 'Verify local proxy port reachability and HTTPS forwarding.',
      testLocalProxy: 'Test Local Proxy',
      trafficTitle: 'Live Traffic',
      downloadRate: 'Download',
      uploadRate: 'Upload',
      totalTraffic: 'Total Transferred',
      activeChannels: 'Active Channels',
      trafficSparklineAria: 'Tunnel throughput sparkline',
      jumpHost: 'Jump Host',
      viaJump: target => `via ${target}`,
      syncRemoteEnv: 'Sync ~/.ssh/environment',
      remoteEnvSynced: 'Synced proxy settings to remote ~/.ssh/environment (for Remote IDE / non-interactive SSH).',
      remoteEnvEffective: 'Verified proxy env is active in fresh non-interactive SSH sessions (for Antigravity / VS Code Remote).',
      remoteEnvSyncFailed: 'Failed to sync remote ~/.ssh/environment; non-interactive SSH sessions may lack proxy env.',
      remoteEnvPermitWarning: 'Remote sshd does not enable PermitUserEnvironment yes, so Remote IDEs (Antigravity, VS Code Remote) did not load proxy env.',
      remoteEnvUnknownWarning: 'Could not verify PermitUserEnvironment on remote sshd and fresh sessions lack proxy env; Remote IDEs may fail to connect.',
      remoteEnvEnableFix: 'Enable PermitUserEnvironment',
      remoteEnvEnabledNotice: 'Enabled PermitUserEnvironment yes and reloaded sshd; verified in a fresh SSH session. Reload or reconnect your Remote IDE window (Antigravity / VS Code Remote) so its remote server restarts with proxy env.',
      remoteEnvEnabledPendingNotice: 'Enabled PermitUserEnvironment yes and reloaded sshd, but the fresh session did not yet report the expected proxy port. Check ~/.ssh/environment or reconnect.',
      remoteEnvViewFix: 'View Fix Command',
      setupSshKey: 'Setup SSH Key & ~/.ssh/config',
      settingUpSshKey: 'Configuring SSH key…',
      keySetupReady: alias => `Passwordless SSH ready · Run ssh ${alias}`,
      keySetupConflictWarning: 'Detected an existing RemoteForward on the same port in ~/.ssh/config; remove the duplicate to avoid port conflicts.',
      keySetupSuccessNotice: (alias, keyPath, switched) =>
        `SSH key setup complete: public key installed, local SSH alias "${alias}" (key: ${keyPath})${switched ? ', switched to private-key auth' : ''}.`,
    },
    activity: {
      title: 'Recent Activity',
      clear: 'Clear',
      empty: 'No recent activity yet. State changes will appear here once you connect or run diagnostics.',
      diagnosticMarker: 'Probe',
      attemptSuffix: attempt => ` · Attempt ${attempt}`,
    },
    serverEditor: {
      addTitle: 'Add Server',
      editTitle: 'Edit Server',
      nameLabel: 'Server Name',
      connectionConfigLegend: 'Connection Configuration',
      sshHost: 'SSH Host',
      sshHostPlaceholder: 'Hostname or IP',
      sshPort: 'SSH Port',
      username: 'Username',
      authMethod: 'Auth Method',
      privateKeyPath: 'Private Key Path',
      localProxyHost: 'Local Proxy Host',
      localProxyPort: 'Local Proxy Port',
      proxyProtocol: 'Proxy Protocol',
      remotePort: 'Remote Listen Port',
      autoReconnect: 'Auto-reconnect on drop',
      credential: 'Credential',
      keepSaved: 'Keep saved credential',
      dontSave: 'Do not save credential',
      replaceSaved: 'Replace saved credential',
      saveToKeychain: 'Save to system credential store',
      forgetSaved: 'Remove saved credential',
      sshPassword: 'SSH Password',
      keyPassphrase: 'Key Passphrase',
      activeEditNote: 'Only the server name can be edited while connected.',
      saveButton: 'Save Server',
      enterCredentialError: 'Please enter the credential to save.',
      agentHint: 'Authenticates via local SSH_AUTH_SOCK (macOS/Linux) or OpenSSH Agent / Pageant (Windows).',
      saveFailedFallback: 'Failed to save server. Please check your input.',
      chooseKeyError: 'Unable to open file picker. You can enter the private key path directly.',
      chooseKeyTitle: 'Select SSH Private Key',
      savedNotice: 'Server configuration saved.',
      detectProxies: 'Auto-Detect Local Proxy',
      detectingProxies: 'Scanning…',
      noProxiesFound: 'No common local proxy ports responded. Enter your proxy port manually.',
      detectFailedFallback: 'Local proxy detection failed.',
      enableJumpHost: 'Connect via Jump Host (ProxyJump)',
      jumpHost: 'Jump Host',
      jumpPort: 'Jump Port',
      jumpUsername: 'Jump Username',
      jumpAuthMethod: 'Jump Auth Method',
      jumpKeyPath: 'Jump Private Key Path',
      jumpHint: 'Jump hosts support local ssh-agent or an unencrypted private key for bastion access.',
      chooseJumpKeyTitle: 'Select Jump Host SSH Private Key',
      syncRemoteEnv: 'Sync proxy to remote ~/.ssh/environment (for Remote IDE / non-interactive SSH)',
      syncRemoteEnvHint: 'Writes a managed block on connect and cleans it up on disconnect. Requires PermitUserEnvironment yes on sshd.',
      autoSetupSshKey: 'Auto-configure SSH key & local ~/.ssh/config after first password login',
      autoSetupSshKeyHint: 'Private key stays in local ~/.ssh/; only the .pub key is added to remote authorized_keys, then local ~/.ssh/config and auth method are updated.',
    },
    credentialDialog: {
      title: name => `Connect to ${name}`,
      saveToKeychain: 'Save to system credential store',
      submitting: 'Submitting…',
      savedNotice: 'Credential saved.',
    },
    confirmDialog: {
      deleteTitle: 'Delete Server',
      forgetTitle: 'Forget Saved Credential',
      deleteMessage: name => `This will delete "${name}", remove its saved credential, and disconnect any active tunnel first.`,
      forgetMessage: name => `You may be prompted to enter credentials again next time you connect to "${name}".`,
      confirmDelete: 'Confirm Delete',
      confirmForget: 'Confirm Remove',
      deletedNotice: 'Server deleted.',
      forgottenNotice: 'Saved credential removed.',
    },
    hostKey: {
      changedTitle: 'Server Host Key Changed',
      confirmTitle: 'Verify Server Host Key',
      warning: 'Verify the fingerprint via a trusted channel. Credentials will only be sent after you confirm.',
      server: 'Server',
      algorithm: 'Algorithm',
      oldFingerprint: 'Previous Fingerprint',
      newFingerprint: 'New Fingerprint',
      fingerprint: 'Fingerprint',
      expiresAt: 'Expires At',
      reject: 'Reject',
      replaceTrusted: 'Replace Trusted Key',
      acceptOnce: 'Trust Once',
      acceptAndRemember: 'Trust & Save',
      confirmFailedFallback: 'Unable to submit host key decision.',
    },
    diagnostics: {
      localTitle: 'Local Proxy Diagnostics',
      remoteTitle: 'Remote Tunnel Diagnostics',
      localDesc: 'Test local TCP reachability and HTTPS forwarding through your local proxy.',
      remoteDesc: 'Send an HTTPS request from the remote server through the reverse tunnel listener.',
      checking: 'Checking…',
      localTcp: 'Local TCP',
      reachable: 'Reachable',
      unreachable: 'Unreachable',
      status: 'Status',
      preparing: 'Preparing',
      target: 'Target',
      result: 'Result',
      elapsed: 'Elapsed',
      cancel: 'Cancel Probe',
      start: 'Run Check',
      probeFailedFallback: 'Unable to complete proxy diagnostics.',
      cancelFailedFallback: 'Failed to cancel diagnostics.',
      phases: {
        queued: 'Queued',
        running: 'Running',
        finished: 'Finished',
      },
      remoteEnvSection: 'Non-Interactive SSH / Remote IDE Environment',
      envFileLabel: '~/.ssh/environment',
      envFileManaged: 'Managed by TunnelDesk',
      envFilePresent: 'Present (unmanaged)',
      envFileMissing: 'Missing',
      permitUserEnvLabel: 'PermitUserEnvironment',
      usePamLabel: 'UsePAM',
      sessionProxyLabel: 'Non-interactive Session Proxy',
      sessionProxyEffective: value => `Active (${value})`,
      sessionProxyMissing: 'Not active in non-interactive session',
      sshdStateEnabled: 'Enabled (yes)',
      sshdStateDisabled: 'Disabled (no)',
      sshdStateUnknown: 'Unknown (sshd_config unreadable)',
      permitUserEnvWarning: 'sshd has PermitUserEnvironment disabled, so Remote IDEs (Antigravity, VS Code Remote, Cursor) cannot read ~/.ssh/environment.',
      permitUserEnvUnknownWarning: 'sshd_config is unreadable and fresh sessions have no proxy env; Remote IDEs may bypass the proxy.',
      enableSshdFix: 'Enable & Verify',
      enablingSshdFix: 'Enabling & reloading sshd…',
      enabledSshdFixNotice: 'Enabled PermitUserEnvironment yes and reloaded sshd. Reload or reconnect your Remote IDE window (Antigravity / VS Code Remote) so its remote server picks up the proxy.',
      reloadIdeHint: 'Tip: Already-running Remote IDE servers (Antigravity / VS Code Remote) keep their old environment until you reload or reconnect the remote window.',
      copySshdFix: 'Copy Safe Fix Command (backup + sshd -t)',
      copiedFixNotice: 'Copied sshd_config fix command to clipboard.',
    },
    proxyCommands: {
      title: 'Remote Proxy Commands',
      description: 'Run in a remote shell session. Applies only to the current shell and its child processes; unsetting will not restore prior values.',
      generating: 'Generating…',
      tabBash: 'Bash / Zsh',
      tabFish: 'Fish',
      tabTools: 'Git & Tools',
      tabIde: 'Remote IDE',
      ideHint: 'For non-interactive SSH sessions used by Antigravity, VS Code Remote, and Cursor (which skip ~/.bashrc).',
      enable: 'Enable Proxy',
      check: 'Verify Proxy',
      clear: 'Unset Variables',
      gitCommand: 'One-off Git Command',
      pipCommand: 'Pip Install via Proxy',
      dockerHint: 'Docker Build Args',
      huggingfaceHint: 'Hugging Face CLI Download',
      sshEnvEnable: 'Write ~/.ssh/environment',
      sshEnvClear: 'Clean ~/.ssh/environment',
      sshdPermitEnvCommand: 'Enable sshd PermitUserEnvironment (with backup & sshd -t)',
      noProxyNote: list => `Active NO_PROXY bypass list: ${list}`,
      copyAria: label => `Copy ${label}`,
      copiedNotice: 'Copied to clipboard.',
      copyFailedError: 'Unable to write to clipboard. Please select and copy the command manually.',
      generateFailedFallback: 'Unable to generate proxy commands.',
    },
    settings: {
      title: 'Settings',
      legend: 'Default Proxy & Diagnostics',
      language: 'Language',
      languageSystem: 'Follow System',
      languageZh: '简体中文',
      languageEn: 'English',
      defaultProxyHost: 'Default Proxy Host',
      defaultProxyPort: 'Default Proxy Port',
      defaultProxyProtocol: 'Default Proxy Protocol',
      diagnosticUrl: 'HTTPS Diagnostic Target',
      noProxy: 'NO_PROXY Bypass List',
      noProxyPlaceholder: 'localhost,127.0.0.1,::1,*.internal',
      noProxyHint: 'Comma-separated hosts, IPs, or CIDRs that bypass the tunnel proxy.',
      saveButton: 'Save Settings',
      saveFailedFallback: 'Failed to save settings.',
      savedNotice: 'Settings saved.',
    },
    sshImport: {
      title: 'Import from ~/.ssh/config',
      description: 'Scan local OpenSSH config (including Include directives and Host * defaults) and batch-create server entries.',
      customPath: 'Config file path (leave blank for default ~/.ssh/config)',
      customPathPlaceholder: 'Default ~/.ssh/config',
      rescan: 'Rescan',
      scanning: 'Scanning…',
      empty: 'No importable SSH host entries were found.',
      alreadyAdded: 'Already added',
      jumpBadge: jump => `ProxyJump: ${jump}`,
      fallbackUsername: 'Fallback Username (used when User is omitted)',
      fallbackUsernamePlaceholder: 'e.g. ubuntu or root',
      useAgentFallback: 'Use System SSH Agent when IdentityFile is omitted',
      startingRemotePort: 'Starting Remote Port (auto-incremented)',
      selectAll: 'Select New',
      clearSelection: 'Clear',
      importSelected: count => `Import Selected (${count})`,
      importing: 'Importing…',
      missingUsernameError: alias => `Host "${alias}" has no User directive; please provide a fallback username.`,
      portRangeError: 'Starting remote port overflows the valid 1024–65535 range for the selected hosts.',
      importedNotice: count => `Imported ${count} server(s).`,
      partialError: (succeeded, failed, firstError) => `Imported ${succeeded}, failed ${failed}: ${firstError}`,
      scanFailedFallback: 'Unable to scan SSH config file.',
    },
    validation: {
      missingServerFields: 'Please enter the server name, host, and username.',
      missingKeyPath: 'Please select or enter an SSH private key path.',
      missingJumpFields: 'Please enter the jump host and username.',
      missingJumpKeyPath: 'Please select or enter the jump host private key path.',
      missingProxyHost: 'Please enter a local proxy host.',
      missingDefaultProxyHost: 'Please enter a default proxy host.',
      invalidDiagnosticUrl: 'Please enter a valid HTTPS diagnostic URL.',
      invalidDiagnosticUrlRules: 'Diagnostic URL must use HTTPS and cannot contain credentials or fragments.',
      invalidNoProxy: 'NO_PROXY may only contain comma-separated hostnames, IPs/CIDRs, and wildcards.',
      portRange: (label, min) => `${label} must be an integer between ${min} and 65535.`,
      portLabels: {
        sshPort: 'SSH port',
        jumpSshPort: 'Jump SSH port',
        localProxyPort: 'Local proxy port',
        remotePort: 'Remote listen port',
        defaultProxyPort: 'Default proxy port',
      },
    },
    remoteTools: {
      title: 'Remote Toolkit',
      description: 'Inspect and install common developer and ML tools on demand through the active reverse tunnel proxy. Nothing is installed automatically on connect.',
      inspecting: 'Inspecting remote environment…',
      inspectFailed: 'Failed to inspect remote tools.',
      rescan: 'Rescan',
      rootLabel: 'root',
      sudoLabel: 'sudo',
      nonRootLabel: 'non-root',
      proxyLabel: url => `Proxy ${url}`,
      installedBadge: 'Installed',
      notInstalledBadge: 'Not installed',
      requiresHint: dep => `Requires ${dep}`,
      autoDepHint: 'Missing dependencies are selected automatically.',
      needsPrivilegeHint: 'Requires root or passwordless sudo',
      noPackageManagerHint: 'No supported package manager detected',
      unsupportedPlatformHint: 'Not supported on this OS or CPU architecture',
      previewSummary: 'Preview install command',
      installSelected: count => `Install selected (${count})`,
      installing: 'Installing…',
      cancelInstall: 'Cancel install',
      progressTitle: 'Install Progress',
      logsTitle: 'Live Output',
      completedNotice: 'Selected tools installed and environment refreshed.',
      cancelledNotice: 'Installation cancelled.',
      failedNotice: reason => `Installation stopped: ${reason}`,
      categories: {
        essentials: 'Essentials',
        ai: 'AI Coding CLI',
        ml: 'ML & Python',
      },
      tools: {
        git: { name: 'Git', description: 'Version control via the system package manager.' },
        tmux: { name: 'tmux', description: 'Terminal multiplexer for long-running GPU jobs.' },
        node: { name: 'Node.js (LTS)', description: 'Official v22 LTS runtime & npm (required by Codex CLI).' },
        codex: { name: 'Codex CLI', description: 'OpenAI Codex CLI (@openai/codex), linked to /usr/local/bin when privileged.' },
        uv: { name: 'uv', description: 'Fast Python package and environment manager from Astral.' },
        miniconda: { name: 'Miniconda', description: 'Lightweight Conda distribution installed silently to ~/miniconda3.' },
      },
      stepStates: {
        pending: 'Pending',
        running: 'Installing',
        succeeded: 'Done',
        failed: 'Failed',
        skipped: 'Skipped',
        cancelled: 'Cancelled',
      },
    },
    states: {
      disconnected: 'Disconnected',
      checkingProxy: 'Checking Local Proxy',
      connecting: 'Connecting SSH',
      awaitingHostKey: 'Awaiting Host Key',
      authenticating: 'Authenticating',
      openingForward: 'Opening Forward',
      connected: 'Connected',
      waitingRetry: 'Waiting to Retry',
      disconnecting: 'Disconnecting',
      cleaningUp: 'Cleaning Up',
      failed: 'Failed',
    },
    outcomes: {
      success: 'Target Reachable',
      redirect: 'Target Redirected',
      targetRejected: 'Target Rejected Request',
      targetError: 'Target Returned Error',
      proxyUnavailable: 'Local Proxy Unreachable',
      networkOrProxy: 'Network or Proxy Failed',
      tlsFailure: 'TLS Verification Failed',
      timedOut: 'Timed Out',
      toolUnavailable: 'curl and python3 Missing (Unverified)',
      execUnavailable: 'Remote Exec Unavailable (Unverified)',
      invalidOutput: 'Invalid Probe Output',
      cancelled: 'Diagnostics Cancelled',
    },
    failures: {
      proxyUnavailable: 'Unable to reach the local proxy. Ensure it is running and check the port.',
      sshNetwork: 'SSH network unreachable or interrupted.',
      sshConnection: 'SSH handshake failed.',
      sshTimeout: 'SSH operation timed out.',
      sshAuthentication: 'SSH authentication failed. Check your password, key, and server auth methods.',
      agentUnavailable: 'Unable to connect to the system SSH agent or no usable keys are loaded. Ensure ssh-agent is running (ssh-add).',
      credentialMissing: 'A password or key passphrase is required for this connection.',
      credentialUnavailable: 'System credential store is unavailable.',
      credentialAccessDenied: 'Access to the system credential store was denied.',
      privateKeyInvalid: 'Unable to read private key. Check the path, format, and passphrase.',
      hostKeyRejected: 'Server host key was rejected.',
      hostKeyChanged: 'Server host key has changed. Verify the new fingerprint via a trusted channel.',
      hostKeyConfirmationRequired: 'Reconnect and verify the server host key.',
      hostKeyConfirmationExpired: 'Host key confirmation expired.',
      forwardRequestRejected: 'Server rejected reverse port forwarding. Check the remote port and sshd AllowTcpForwarding policy.',
      listenerUnverified: 'Server accepted forwarding, but the remote listener could not be verified; stopped tunnel.',
      listenerToolUnavailable: 'Neither ss, netstat, nor readable /proc/net/tcp was found on the remote host. Check the remote environment and PATH.',
      listenerExecUnavailable: 'Unable to run remote listener check over SSH exec. Check command permissions.',
      listenerCheckTimedOut: 'Remote listener verification timed out. Please try again.',
      listenerOutputInvalid: 'Remote listener verification command returned unrecognized output.',
      listenerPortInUse: 'Remote listen port is already in use by another TCP service. Choose another port.',
      listenerAddressMismatch: 'Remote listener bound outside 127.0.0.1; stopped tunnel. Check GatewayPorts in sshd_config.',
      transportLost: 'SSH session disconnected.',
      cleanupIncomplete: 'SSH resource cleanup has not been confirmed.',
    },
    failureFallback: 'Connection failed.',
    errors: {
      revisionConflict: 'Configuration was updated elsewhere. Review the latest state and submit again.',
      credentialMissing: 'A password or key passphrase is required for this connection.',
      agentUnavailable: 'System SSH agent is unavailable or has no keys loaded.',
      credentialUnavailable: 'System credential store is unavailable.',
      credentialAccessDenied: 'Access to the system credential store was denied.',
      credentialDecisionRequired: 'Explicitly choose whether to replace or remove the saved credential when changing identity.',
      dataDirectoryInUse: 'The data directory is already in use by another TunnelDesk window.',
      storage: 'Unable to access local storage.',
      notFound: 'The requested item no longer exists.',
      appClosing: 'TunnelDesk is shutting down.',
      connectionActive: 'Disconnect this server before modifying connection settings or credentials.',
      staleOperation: 'This connection operation has already ended or changed. Please refresh and retry.',
      hostKeyConfirmationExpired: 'Host key confirmation expired. Please reconnect.',
      diagnosticBusy: 'A diagnostic check is already running.',
      toolInstallBusy: 'A tool installation is already running for this server.',
      cleanupIncomplete: 'Tunnel cleanup is not yet confirmed. Please retry shortly.',
      validation: 'Invalid input. Check host, ports, or credential length.',
      listenerExecUnavailable: 'Remote SSH command execution failed. Check permissions and try again.',
      listenerOutputInvalid: 'Remote command returned unexpected output; changes were rolled back.',
      listenerCheckTimedOut: 'Remote command timed out. Please try again.',
      sshTimeout: 'Remote SSH operation timed out. Check the connection and try again.',
    },
    errorFallback: 'Operation failed. Please try again.',
    cleanup: {
      localIncomplete: 'Local tunnel resource cleanup has not been confirmed.',
      remoteUnconfirmed: 'Connection closed, but remote listener release could not be confirmed.',
    },
  },
}
