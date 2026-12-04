import type { ServerDraft, Settings } from '../types/contracts'

export function validateDraft(draft: ServerDraft): ServerDraft {
  const normalized = { ...draft, name: draft.name.trim(), host: draft.host.trim(), username: draft.username.trim(),
    keyPath: draft.authMethod === 'privateKey' ? draft.keyPath?.trim() || null : null,
    proxy: { ...draft.proxy, loopbackHost: draft.proxy.loopbackHost.trim() } }
  if (!normalized.name || !normalized.host || !normalized.username) throw new Error('请填写服务器名称、地址和用户名。')
  if (normalized.authMethod === 'privateKey' && !normalized.keyPath) throw new Error('请选择或填写 SSH 私钥路径。')
  checkPort(normalized.sshPort, 1, 'SSH 端口')
  checkPort(normalized.proxy.port, 1, '本机代理端口')
  checkPort(normalized.remotePort, 1024, '远端监听端口')
  if (!normalized.proxy.loopbackHost) throw new Error('请填写本机代理地址。')
  return normalized
}

export function validateSettings(settings: Settings): Settings {
  checkPort(settings.defaultProxy.port, 1, '默认代理端口')
  const defaultProxy = { ...settings.defaultProxy, loopbackHost: settings.defaultProxy.loopbackHost.trim() }
  if (!defaultProxy.loopbackHost) throw new Error('请填写默认代理地址。')
  let target: URL
  try { target = new URL(settings.diagnosticUrl) } catch { throw new Error('请输入有效的 HTTPS 诊断地址。') }
  if (target.protocol !== 'https:' || target.username || target.password || target.hash) {
    throw new Error('诊断地址必须使用 HTTPS，且不能包含登录信息或片段。')
  }
  return { ...settings, defaultProxy, diagnosticUrl: settings.diagnosticUrl.trim() }
}

function checkPort(value: number, minimum: number, label: string) {
  if (!Number.isInteger(value) || value < minimum || value > 65535) {
    throw new Error(label + '须在 ' + minimum + '–65535 之间。')
  }
}
