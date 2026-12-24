export type Protocol = 'http' | 'socks5'
export type AuthMethod = 'password' | 'privateKey' | 'agent'
export type JumpHostAuthMethod = 'privateKey' | 'agent'
export type ProxyConfig = { loopbackHost: string; port: number; protocol: Protocol }
export type DetectedProxy = ProxyConfig & { label: string }
export type JumpHostConfig = {
  host: string
  sshPort: number
  username: string
  authMethod: JumpHostAuthMethod
  keyPath: string | null
}
export type ServerDraft = {
  name: string; host: string; sshPort: number; username: string; authMethod: AuthMethod
  keyPath: string | null; jumpHost: JumpHostConfig | null; proxy: ProxyConfig; remotePort: number; autoReconnect: boolean
  syncRemoteEnv: boolean; autoSetupSshKey: boolean
}
export type Server = ServerDraft & { id: string; revision: number; hasSavedCredential: boolean }
export type Settings = { revision: number; closeToTray: boolean; defaultProxy: ProxyConfig; diagnosticUrl: string; noProxy: string }
export type CredentialUpdate = { kind: 'keep' | 'forget' } | { kind: 'replace'; secret: string }
export type Context = { serverId: string; operationId: string; attemptId: number }
export type HostDecision = 'reject' | 'acceptOnce' | 'acceptAndRemember' | 'replaceTrusted'
export type PendingHostKey = Context & {
  requestId: string; host: string; port: number; algorithm: string; fingerprint: string
  oldFingerprint: string | null; expiresAt: string
}
export type ConnectionState = 'disconnected' | 'checkingProxy' | 'connecting' | 'awaitingHostKey'
  | 'authenticating' | 'openingForward' | 'connected' | 'waitingRetry' | 'disconnecting' | 'cleaningUp' | 'failed'
export type Health = 'unknown' | 'unverified' | 'checking' | 'healthy' | 'degraded'
export type DisconnectReport = { localCleanupComplete: boolean; remoteListenerReleaseConfirmed: boolean | null }
export type SshdDirectiveState = 'enabled' | 'disabled' | 'unknown'
export type RemoteEnvInspection = {
  envFileExists: boolean
  envFileManaged: boolean
  permitUserEnvironment: SshdDirectiveState
  usePam: SshdDirectiveState
  activeProxyEnv: string | null
  activeNoProxy: string | null
  effectiveForPort: boolean
  canConfigureSshd: boolean
}
export type RemoteEnvSyncStatus = {
  synced: boolean
  permitUserEnvironment: SshdDirectiveState
  usePam: SshdDirectiveState
  effectiveInSession: boolean
  canConfigureSshd: boolean
}
export type SshKeySetupReport = {
  keyPath: string
  createdNewKey: boolean
  remoteKeyAdded: boolean
  sshConfigPath: string
  sshConfigAlias: string
  sshConfigUpdated: boolean
  knownHostsUpdated?: boolean
  switchedToPrivateKey: boolean
  remoteForwardConflict: boolean
}
export type ConnectionSnapshot = Omit<Context, 'operationId'> & {
  operationId: string | null; seq: string; state: ConnectionState; health: Health; connectedAt: string | null
  lastError: string | null; failureStage: string | null; retryAt: string | null; checkedAt: string | null
  checkedTarget: string | null; checkOutcome: ProbeOutcome | null; healthStale: boolean
  cleanup: DisconnectReport | null; pendingHostKey: PendingHostKey | null
  remoteEnvStatus: RemoteEnvSyncStatus | null; keySetupStatus: SshKeySetupReport | null
}
export type ProbeOutcome = 'success' | 'redirect' | 'targetRejected' | 'targetError' | 'proxyUnavailable'
  | 'networkOrProxy' | 'tlsFailure' | 'timedOut' | 'toolUnavailable' | 'execUnavailable' | 'invalidOutput' | 'cancelled'
export type ProbeResult = { outcome: ProbeOutcome; httpStatus: number | null }
export type LocalResult = { tcpReachable: boolean; https: ProbeResult }
export type Diagnostic = Context & {
  runId: string; target: string; source: 'automatic' | 'manual'; phase: 'queued' | 'running' | 'finished'
  elapsedMs: number | null; result: ProbeResult | null
}
export type Catalog = { generation: string; servers: Server[]; connections: ConnectionSnapshot[]; diagnostics: Diagnostic[] }
export type Startup = { storageReady: boolean; credentialError: string | null; pendingCleanupCount: number }
export type Bootstrap = Catalog & { schemaVersion: number; settings: Settings; startup: Startup }
export type Mutation<T> = { value: T; cleanupPending: boolean }
export type ProxyCommands = {
  enable: string; clear: string; check: string; scope: string
  noProxy: string; fishEnable: string; fishClear: string
  gitCommand: string; pipCommand: string; dockerHint: string; huggingfaceHint: string
  sshEnvEnable: string; sshEnvClear: string; sshdPermitEnvCommand: string
}
export type PublicError = { code: string; message: string; field: string | null; retryable: boolean }
export type TrafficMetrics = {
  serverId: string; operationId: string; bytesUp: string; bytesDown: string
  rateUpBps: number; rateDownBps: number; activeChannels: number; sampledAt: string
}
export type JumpHostSuggestion = {
  host: string
  sshPort: number
  username: string | null
  keyPath: string | null
}
export type SshConfigEntry = {
  alias: string; host: string; sshPort: number; username: string | null
  keyPath: string | null; proxyJump: string | null; jumpSuggestion: JumpHostSuggestion | null; alreadyExists: boolean
}
export type ToolId = 'git' | 'tmux' | 'node' | 'codex' | 'uv' | 'miniconda'
export type ToolCategory = 'essentials' | 'ai' | 'ml'
export type PackageManager = 'apt' | 'dnf' | 'yum' | 'apk' | 'brew' | 'unknown'
export type RemoteSystemInfo = {
  os: string; arch: string; packageManager: PackageManager
  isRoot: boolean; hasPasswordlessSudo: boolean; shell: string
}
export type ToolStatus = {
  id: ToolId; category: ToolCategory; installed: boolean; version: string | null; path: string | null
  requires: ToolId[]; requiresPrivilege: boolean; touchesShellRc: boolean
  canInstall: boolean; blockedReason: string | null; previewCommand: string
}
export type RemoteToolsInspection = {
  system: RemoteSystemInfo; proxyUrl: string; tools: ToolStatus[]
}
export type ToolInstallPhase = 'queued' | 'running' | 'finished' | 'cancelled'
export type ToolStepState = 'pending' | 'running' | 'succeeded' | 'failed' | 'skipped' | 'cancelled'
export type ToolInstallStep = { id: ToolId; state: ToolStepState; exitCode: number | null; error: string | null }
export type ToolInstallSnapshot = {
  runId: string; serverId: string; operationId: string; attemptId: number
  phase: ToolInstallPhase; currentTool: ToolId | null; steps: ToolInstallStep[]; logs: string[]; error: string | null
}
