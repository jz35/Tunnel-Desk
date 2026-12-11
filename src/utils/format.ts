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
