import type { Bootstrap, ConnectionSnapshot, Server } from '../types/contracts'
export const server: Server = { id: 'one', revision: 1, name: '测试服务器', host: 'server.test', username: 'test', sshPort: 22,
  authMethod: 'password', keyPath: null, jumpHost: null, proxy: { loopbackHost: '127.0.0.1', port: 7892, protocol: 'http' },
  remotePort: 17893, autoReconnect: true, syncRemoteEnv: false, autoSetupSshKey: false, hasSavedCredential: false }
export const idle: ConnectionSnapshot = { serverId: server.id, operationId: null, seq: '0', attemptId: 0,
  state: 'disconnected', health: 'unknown', healthStale: false, pendingHostKey: null, connectedAt: null,
  retryAt: null, lastError: null, failureStage: null, checkedAt: null, checkedTarget: null, checkOutcome: null, cleanup: null,
  remoteEnvStatus: null, keySetupStatus: null }
export const bootstrap: Bootstrap = { schemaVersion: 1, generation: '3', servers: [server], connections: [idle], diagnostics: [],
  startup: { storageReady: true, credentialError: null, pendingCleanupCount: 0 },
  settings: { revision: 1, closeToTray: true, defaultProxy: server.proxy, diagnosticUrl: 'https://example.com/', noProxy: 'localhost,127.0.0.1,::1' } }
