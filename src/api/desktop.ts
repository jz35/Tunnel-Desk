import { invoke, isTauri } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { EventCallback } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-dialog'
import { writeText } from '@tauri-apps/plugin-clipboard-manager'
import type {
  Bootstrap, Catalog, ConnectionSnapshot, CredentialUpdate, Diagnostic, DisconnectReport, HostDecision,
  LocalResult, Mutation, PendingHostKey, ProxyCommands, ProxyConfig, PublicError, Server, ServerDraft, Settings,
} from '../types/contracts'

export const desktop = {
  available: isTauri,
  bootstrap: () => invoke<Bootstrap>('bootstrap'),
  list: () => invoke<Catalog>('list_servers'),
  save: (draft: ServerDraft, credentialUpdate: CredentialUpdate, server?: Server) =>
    invoke<Mutation<Server>>('save_server', {
      input: { draft, credentialUpdate, serverId: server?.id, expectedRevision: server?.revision },
    }),
  delete: ({ id, revision }: Server) => invoke<Mutation<DisconnectReport | null>>('delete_server', { serverId: id, expectedRevision: revision }),
  forget: ({ id, revision }: Server) => invoke<Mutation<Server>>('forget_credentials', { serverId: id, expectedRevision: revision }),
  connect: (serverId: string, secret?: string) => invoke<string>('connect_server', { serverId, secret }),
  disconnect: (serverId: string, operationId: string) => invoke<DisconnectReport>('disconnect_server', { serverId, operationId }),
  disconnectAll: () => invoke<{ serverId: string; report: DisconnectReport | null; error: PublicError | null }[]>('disconnect_all'),
  snapshot: (serverId: string) => invoke<ConnectionSnapshot>('get_connection_snapshot', { serverId }),
  confirm: (key: PendingHostKey, decision: HostDecision) =>
    invoke<void>('confirm_host_key', { serverId: key.serverId, operationId: key.operationId, attemptId: key.attemptId, requestId: key.requestId, decision }),
  localProbe: (proxy: ProxyConfig) => invoke<LocalResult>('test_local_proxy', { proxy }),
  diagnose: (serverId: string, operationId: string) => invoke<string>('diagnose_server', { serverId, operationId }),
  diagnosis: (runId: string) => invoke<Diagnostic>('get_diagnostic_snapshot', { runId }),
  cancelDiagnosis: (runId: string) => invoke<void>('cancel_diagnostic', { runId }),
  commands: (serverId: string) => invoke<ProxyCommands>('get_proxy_commands', { serverId }),
  saveSettings: (settings: Settings) => invoke<Settings>('save_settings', { settings }),
  chooseKey: () => open({ title: '选择 SSH 私钥', directory: false, multiple: false }),
  copy: writeText,
  listen: <T,>(event: string, handler: EventCallback<T>) => listen(event, handler, { target: 'main' }),
}

export const errorCode = (error: unknown) =>
  typeof error === 'object' && error !== null && 'code' in error && typeof error.code === 'string' ? error.code : null

const errorLabels: Record<string, string> = {
  revisionConflict: '配置已更新，请核对新配置后重新提交。',
  credentialMissing: '本次连接需要密码或私钥口令。',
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
  cleanupIncomplete: '尚未确认连接清理。请稍后重试。',
  validation: '输入不符合要求，请检查地址、端口或凭据长度。',
}
export function describeError(error: unknown, fallback = '操作失败，请重试。') {
  return errorLabels[errorCode(error) ?? ''] ?? fallback
}
