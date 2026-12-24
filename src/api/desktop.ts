import { invoke, isTauri } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { EventCallback } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-dialog'
import { writeText } from '@tauri-apps/plugin-clipboard-manager'
import { messages } from '../i18n/messages'
import type { Locale } from '../i18n/messages'
import type {
  Bootstrap, Catalog, ConnectionSnapshot, CredentialUpdate, DetectedProxy, Diagnostic, DisconnectReport, HostDecision,
  LocalResult, Mutation, PendingHostKey, ProxyCommands, ProxyConfig, PublicError, RemoteEnvInspection,
  RemoteToolsInspection, Server, ServerDraft, Settings, SshConfigEntry, SshKeySetupReport, ToolId, ToolInstallSnapshot,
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
  detectProxies: () => invoke<DetectedProxy[]>('detect_local_proxies'),
  scanSshConfig: (path?: string) => invoke<SshConfigEntry[]>('scan_ssh_config', { path }),
  diagnose: (serverId: string, operationId: string) => invoke<string>('diagnose_server', { serverId, operationId }),
  diagnosis: (runId: string) => invoke<Diagnostic>('get_diagnostic_snapshot', { runId }),
  cancelDiagnosis: (runId: string) => invoke<void>('cancel_diagnostic', { runId }),
  inspectRemoteEnv: (serverId: string, operationId: string) =>
    invoke<RemoteEnvInspection>('inspect_remote_env', { serverId, operationId }),
  enablePermitUserEnvironment: (serverId: string, operationId: string) =>
    invoke<RemoteEnvInspection>('enable_permit_user_environment', { serverId, operationId }),
  setupSshKey: (serverId: string, operationId: string) =>
    invoke<SshKeySetupReport>('setup_ssh_key', { serverId, operationId }),
  inspectRemoteTools: (serverId: string, operationId: string) =>
    invoke<RemoteToolsInspection>('inspect_remote_tools', { serverId, operationId }),
  startToolInstall: (serverId: string, operationId: string, toolIds: ToolId[]) =>
    invoke<string>('start_tool_install', { serverId, operationId, toolIds }),
  toolInstallSnapshot: (runId: string) =>
    invoke<ToolInstallSnapshot>('get_tool_install_snapshot', { runId }),
  cancelToolInstall: (runId: string) =>
    invoke<void>('cancel_tool_install', { runId }),
  commands: (serverId: string) => invoke<ProxyCommands>('get_proxy_commands', { serverId }),
  saveSettings: (settings: Settings) => invoke<Settings>('save_settings', { settings }),
  setLocale: (locale: string) => invoke<void>('set_locale', { locale }),
  chooseKey: (title?: string) => open({ title: title ?? messages['zh-CN'].serverEditor.chooseKeyTitle, directory: false, multiple: false }),
  copy: writeText,
  listen: <T,>(event: string, handler: EventCallback<T>) => listen(event, handler, { target: 'main' }),
}

export const errorCode = (error: unknown) =>
  typeof error === 'object' && error !== null && 'code' in error && typeof error.code === 'string' ? error.code : null

export function describeError(error: unknown, fallback?: string, locale: Locale = 'zh-CN') {
  const dict = messages[locale]
  return dict.errors[errorCode(error) ?? ''] ?? fallback ?? dict.errorFallback
}
