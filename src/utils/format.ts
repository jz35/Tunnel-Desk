import { messages } from '../i18n/messages'
import type { Locale } from '../i18n/messages'
import type { ConnectionSnapshot, ConnectionState, DisconnectReport, ProbeOutcome, ProbeResult, Server } from '../types/contracts'

export const stateLabel: Record<ConnectionState, string> = messages['zh-CN'].states
export const outcomeLabel: Record<ProbeOutcome, string> = messages['zh-CN'].outcomes

export const getStateLabel = (state: ConnectionState, locale: Locale = 'zh-CN') => messages[locale].states[state]
export const getOutcomeLabel = (outcome: ProbeOutcome, locale: Locale = 'zh-CN') => messages[locale].outcomes[outcome]
export const failureText = (code: string, locale: Locale = 'zh-CN') =>
  messages[locale].failures[code] ?? messages[locale].failureFallback
export const isActive = (snapshot?: ConnectionSnapshot) => Boolean(snapshot?.operationId && snapshot.state !== 'disconnected' && snapshot.state !== 'failed')
export const endpoint = (host: string, port: number) => (host.includes(':') ? '[' + host + ']' : host) + ':' + port
export const serverEndpoint = (server: Server) => server.username + '@' + endpoint(server.host, server.sshPort)
export const describeProbe = (result: ProbeResult, locale: Locale = 'zh-CN') =>
  getOutcomeLabel(result.outcome, locale) + (result.httpStatus ? ' · HTTP ' + result.httpStatus : '')
export const timeLabel = (value: string | number, locale: Locale = 'zh-CN') =>
  new Date(value).toLocaleTimeString(locale, { hour12: false })
export function cleanupText(report: DisconnectReport | null, locale: Locale = 'zh-CN'): string | null {
  if (!report) return null
  if (!report.localCleanupComplete) return messages[locale].cleanup.localIncomplete
  if (report.remoteListenerReleaseConfirmed === false) return messages[locale].cleanup.remoteUnconfirmed
  return null
}

const BYTE_UNITS = ['B', 'KB', 'MB', 'GB', 'TB'] as const
export function formatBytes(raw: number | string | bigint): string {
  const num = typeof raw === 'bigint' ? Number(raw) : typeof raw === 'string' ? Number(raw) : raw
  if (!Number.isFinite(num) || num <= 0) return '0 B'
  let value = num
  let unit = 0
  while (value >= 1024 && unit < BYTE_UNITS.length - 1) {
    value /= 1024
    unit += 1
  }
  const digits = unit === 0 ? 0 : value >= 100 ? 0 : value >= 10 ? 1 : 2
  return `${value.toFixed(digits)} ${BYTE_UNITS[unit]}`
}
export const formatRate = (bps: number): string => `${formatBytes(bps)}/s`
