import { messages } from '../i18n/messages'
import type { Locale } from '../i18n/messages'
import type { ServerDraft, Settings } from '../types/contracts'

export function validateDraft(draft: ServerDraft, locale: Locale = 'zh-CN'): ServerDraft {
  const v = messages[locale].validation
  const jumpHost = draft.jumpHost
    ? {
        ...draft.jumpHost,
        host: draft.jumpHost.host.trim(),
        username: draft.jumpHost.username.trim(),
        keyPath: draft.jumpHost.authMethod === 'privateKey' ? draft.jumpHost.keyPath?.trim() || null : null,
      }
    : null
  const normalized: ServerDraft = {
    ...draft,
    name: draft.name.trim(),
    host: draft.host.trim(),
    username: draft.username.trim(),
    keyPath: draft.authMethod === 'privateKey' ? draft.keyPath?.trim() || null : null,
    jumpHost,
    proxy: { ...draft.proxy, loopbackHost: draft.proxy.loopbackHost.trim() },
  }
  if (!normalized.name || !normalized.host || !normalized.username) throw new Error(v.missingServerFields)
  if (normalized.authMethod === 'privateKey' && !normalized.keyPath) throw new Error(v.missingKeyPath)
  checkPort(normalized.sshPort, 1, v.portLabels.sshPort, locale)
  if (normalized.jumpHost) {
    if (!normalized.jumpHost.host || !normalized.jumpHost.username) throw new Error(v.missingJumpFields)
    if (normalized.jumpHost.authMethod === 'privateKey' && !normalized.jumpHost.keyPath) throw new Error(v.missingJumpKeyPath)
    checkPort(normalized.jumpHost.sshPort, 1, v.portLabels.jumpSshPort, locale)
  }
  checkPort(normalized.proxy.port, 1, v.portLabels.localProxyPort, locale)
  checkPort(normalized.remotePort, 1024, v.portLabels.remotePort, locale)
  if (!normalized.proxy.loopbackHost) throw new Error(v.missingProxyHost)
  return normalized
}

export function validateSettings(settings: Settings, locale: Locale = 'zh-CN'): Settings {
  const v = messages[locale].validation
  checkPort(settings.defaultProxy.port, 1, v.portLabels.defaultProxyPort, locale)
  const defaultProxy = { ...settings.defaultProxy, loopbackHost: settings.defaultProxy.loopbackHost.trim() }
  if (!defaultProxy.loopbackHost) throw new Error(v.missingDefaultProxyHost)
  let target: URL
  try { target = new URL(settings.diagnosticUrl) } catch { throw new Error(v.invalidDiagnosticUrl) }
  if (target.protocol !== 'https:' || target.username || target.password || target.hash) {
    throw new Error(v.invalidDiagnosticUrlRules)
  }
  const noProxy = normalizeNoProxy(settings.noProxy, v.invalidNoProxy)
  return { ...settings, defaultProxy, diagnosticUrl: settings.diagnosticUrl.trim(), noProxy }
}

function normalizeNoProxy(value: string, errorMessage: string): string {
  const trimmed = value.trim()
  if (trimmed.length > 512) throw new Error(errorMessage)
  const parts = trimmed.split(',').map(item => item.trim()).filter(Boolean)
  for (const part of parts) {
    if (!/^[A-Za-z0-9.:_/*-]+$/.test(part)) throw new Error(errorMessage)
  }
  return parts.length ? parts.join(',') : 'localhost,127.0.0.1,::1'
}

function checkPort(value: number, minimum: number, label: string, locale: Locale) {
  if (!Number.isInteger(value) || value < minimum || value > 65535) {
    throw new Error(messages[locale].validation.portRange(label, minimum))
  }
}
