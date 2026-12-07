import type { ConnectionSnapshot, ConnectionState, DisconnectReport, ProbeOutcome, ProbeResult, Server } from '../types/contracts'

export const stateLabel: Record<ConnectionState, string> = {
  disconnected: '未连接', checkingProxy: '检查本机代理', connecting: '连接 SSH', awaitingHostKey: '等待确认指纹',
  authenticating: '验证登录凭据', openingForward: '建立反向转发', connected: '隧道已连接',
  waitingRetry: '等待重连', disconnecting: '正在断开', cleaningUp: '正在清理', failed: '连接失败',
}
export const outcomeLabel: Record<ProbeOutcome, string> = {
  success: '目标可达', redirect: '目标返回重定向', targetRejected: '目标站点拒绝请求', targetError: '目标站点返回错误',
  proxyUnavailable: '本机代理不可达', networkOrProxy: '网络或代理协商失败', tlsFailure: 'TLS 验证失败', timedOut: '检查超时',
  toolUnavailable: '缺少 curl，代理未验证', execUnavailable: '无法执行远端检查，代理未验证',
  invalidOutput: '诊断输出异常', cancelled: '诊断已取消',
}
const failureLabel: Record<string, string> = {
  proxyUnavailable: '无法连接本机代理。请检查代理是否运行，以及端口是否正确。',
  sshNetwork: 'SSH 网络中断或不可达。', sshConnection: 'SSH 握手失败。', sshTimeout: 'SSH 操作超时。',
  sshAuthentication: 'SSH 认证失败。请核对密码、私钥和服务器支持的登录方式。',
  credentialMissing: '需要本次连接的密码或私钥口令。', credentialUnavailable: '系统凭据库不可用。',
  credentialAccessDenied: '系统凭据库拒绝访问。', privateKeyInvalid: '无法读取私钥，请核对路径、格式和口令。',
  hostKeyRejected: '主机指纹未获信任。', hostKeyChanged: '主机公钥已变更，请从可信渠道核对指纹。',
  hostKeyConfirmationRequired: '请重新发起连接并确认主机指纹。', hostKeyConfirmationExpired: '指纹确认已过期。',
  forwardRequestRejected: '服务端拒绝反向转发。请检查远端端口和 SSH 转发策略。',
  listenerUnverified: 'SSH 服务端接受了转发，但未查到对应的远端监听，已停止连接。',
  listenerToolUnavailable: '远端 SSH 会话找不到可用的 ss 或 netstat。请检查服务器上的工具和 PATH。',
  listenerExecUnavailable: '无法通过 SSH 执行远端监听检查。请检查账号的远程命令权限和登录 shell。',
  listenerCheckTimedOut: '远端监听检查超时。请检查服务器响应后重试。',
  listenerOutputInvalid: '远端监听检查命令失败或返回了无法识别的输出。请检查 ss 或 netstat 的版本和输出。',
  listenerPortInUse: '远端监听端口已有 TCP 服务使用。请在 TunnelDesk 中改用空闲的远端监听端口。',
  listenerAddressMismatch: '远端实际监听了 127.0.0.1 以外的地址，已停止连接。请检查服务器的 SSH 监听绑定设置（如 GatewayPorts）。',
  transportLost: 'SSH 会话已中断。', cleanupIncomplete: '尚未确认 SSH 资源清理。',
}

export const failureText = (code: string) => failureLabel[code] ?? '连接操作失败。'
export const isActive = (snapshot?: ConnectionSnapshot) => Boolean(snapshot?.operationId && snapshot.state !== 'disconnected' && snapshot.state !== 'failed')
export const endpoint = (host: string, port: number) => (host.includes(':') ? '[' + host + ']' : host) + ':' + port
export const serverEndpoint = (server: Server) => server.username + '@' + endpoint(server.host, server.sshPort)
export const describeProbe = (result: ProbeResult) => outcomeLabel[result.outcome] + (result.httpStatus ? ' · HTTP ' + result.httpStatus : '')
export const timeLabel = (value: string | number) => new Date(value).toLocaleTimeString('zh-CN', { hour12: false })
export function cleanupText(report: DisconnectReport | null): string | null {
  if (!report) return null
  if (!report.localCleanupComplete) return '尚未确认本地隧道资源清理。'
  if (report.remoteListenerReleaseConfirmed === false) return '连接已结束，远端监听释放尚未确认。'
  return null
}
