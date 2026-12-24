import { useEffect, useState } from 'react'
import { describeError, desktop, errorCode } from './api/desktop'
import { ActivityLog } from './components/ActivityLog'
import { ConnectionPanel } from './components/ConnectionPanel'
import { CredentialDialog } from './components/CredentialDialog'
import { DiagnosticsDialog } from './components/DiagnosticsDialog'
import { Dialog } from './components/Dialog'
import { HostKeyDialog } from './components/HostKeyDialog'
import { BrandLogo, CloseIcon, PlusIcon, PowerIcon } from './components/Icons'
import { ProxyCommandsDialog, type CommandTab } from './components/ProxyCommandsDialog'
import { RemoteToolsDialog } from './components/RemoteToolsDialog'
import { ServerEditor } from './components/ServerEditor'
import { ServerSidebar } from './components/ServerSidebar'
import { SettingsDialog } from './components/SettingsDialog'
import { SshConfigImportDialog } from './components/SshConfigImportDialog'
import { useI18n } from './i18n'
import { useDesktopEvents } from './state/useDesktopEvents'
import type { Mutation, Server } from './types/contracts'
import { cleanupText, isActive } from './utils/format'

type Theme = 'light' | 'dark'
function initialTheme(): Theme {
  try {
    const saved = window.localStorage.getItem('tunneldesk.theme')
    if (saved === 'light' || saved === 'dark') return saved
  } catch { /* ignore */ }
  return window.matchMedia?.('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
}

type Panel = 'add' | 'edit' | 'delete' | 'forget' | 'credential' | 'local' | 'remote' | 'commands' | 'settings' | 'import' | 'tools'
type Notice = { text: string; error?: boolean }
type Modal = { kind: Panel; serverId?: string; commandsTab?: CommandTab }

export function App() {
  const { locale, t } = useI18n()
  const { store, dispatch, startupError, shutdown, refresh, restart } = useDesktopEvents()
  const [selected, setSelected] = useState<string>()
  const [modal, setModal] = useState<Modal | null>(null)
  const [notice, setNotice] = useState<Notice | null>(null)
  const [busy, setBusy] = useState(false)
  const [seenCredentials, setSeenCredentials] = useState<Set<string>>(new Set())
  const [handledKeys, setHandledKeys] = useState<Set<string>>(new Set())
  const [hiddenRuns, setHiddenRuns] = useState<Set<string>>(new Set())
  const [theme, setTheme] = useState<Theme>(initialTheme)
  useEffect(() => {
    document.documentElement.dataset.theme = theme
    try { window.localStorage.setItem('tunneldesk.theme', theme) } catch { /* ignore */ }
  }, [theme])
  const toggleTheme = () => setTheme(current => current === 'dark' ? 'light' : 'dark')
  const servers = store.catalog?.servers ?? []
  const server = servers.find(item => item.id === selected) ?? servers[0]
  const snapshot = server && store.connections[server.id]
  const modalServer = servers.find(item => item.id === modal?.serverId)
  const pending = Object.values(store.connections).find(item => item.pendingHostKey && !handledKeys.has(item.pendingHostKey.requestId))?.pendingHostKey
  const diagnostics = Object.values(store.diagnostics).filter(item => item.serverId === server?.id)
  useEffect(() => {
    if (!modal && !pending && snapshot?.state === 'failed' && snapshot.lastError === 'credentialMissing'
      && snapshot.operationId && !seenCredentials.has(snapshot.operationId)) {
      const operation = snapshot.operationId
      setSeenCredentials(current => new Set([...current, operation].slice(-64)))
      setModal({ kind: 'credential', serverId: snapshot.serverId })
    }
  }, [modal, pending, snapshot, seenCredentials])

  function show(kind: Panel, commandsTab?: CommandTab) { setModal({ kind, serverId: server?.id, commandsTab }) }
  function close() { setModal(null) }
  function cleanupNotice(result: Mutation<unknown>, text: string) {
    setNotice({ text: result.cleanupPending ? text + t.topbar.cleanupPendingSuffix : text, error: result.cleanupPending })
  }
  async function refreshAfterMutation() {
    try { await refresh() } catch { setNotice({ text: t.topbar.refreshAfterSaveFailed, error: true }) }
  }
  async function run(action: () => Promise<void>) {
    setBusy(true); setNotice(null)
    try { await action() } catch (err) { setNotice({ text: describeError(err, undefined, locale), error: true }) }
    finally { setBusy(false) }
  }
  async function connect(target: Server, secret?: string) {
    await desktop.connect(target.id, secret)
    try { dispatch({ type: 'connection', value: await desktop.snapshot(target.id) }) }
    catch { void refresh().catch(() => {}) }
  }

  if (!store.catalog || shutdown !== 'running') return <main className="boot">
    <div className="brand-mark"><BrandLogo size={20} /></div><h1>TunnelDesk</h1>
    {shutdown === 'closing' ? <p role="status">{t.boot.closing}</p>
      : shutdown === 'failed' ? <p className="notice error" role="alert">{t.boot.shutdownFailed}</p>
      : startupError ? <><p className="notice error" role="alert">{startupError}</p><button className="secondary" onClick={restart}>{t.common.retry}</button></>
      : <p role="status">{t.boot.loading}</p>}
  </main>
  const { settings, startup } = store.catalog
  const anyActive = Object.values(store.connections).some(isActive)
  return <div className="workspace">
    <ServerSidebar servers={servers} connections={store.connections} selected={server?.id} theme={theme} toggleTheme={toggleTheme} select={setSelected} add={() => show('add')} importConfig={() => show('import')} settings={() => show('settings')} />
    <main className="main">
      <div className="topbar">
        <span className="topbar-title">{t.topbar.title} <span className="topbar-badge">{t.topbar.badge}</span></span>
        {anyActive && <button className="secondary danger-text" disabled={busy} onClick={() => void run(async () => {
          const reports = await desktop.disconnectAll()
          const issues = reports.flatMap(({ serverId, error, report }) => {
            const reason = error ? describeError(error, undefined, locale) : cleanupText(report, locale)
            const name = servers.find(item => item.id === serverId)?.name ?? t.topbar.serverFallback
            return reason ? [locale === 'zh-CN' ? `${name}：${reason}` : `${name}: ${reason}`] : []
          })
          setNotice({ text: issues.length ? issues.join(' ') : t.topbar.disconnectedAll, error: Boolean(issues.length) })
        })}><PowerIcon size={14} />{t.topbar.disconnectAll}</button>}
      </div>
      {startupError && <div className="notice error" role="alert">{startupError} <button className="text-button" onClick={restart}>{t.common.resync}</button></div>}
      {(startup.credentialError || startup.pendingCleanupCount > 0) && <p className="notice" role="status">
        {startup.credentialError ? t.topbar.credentialUnavailable : ''}{startup.pendingCleanupCount > 0 ? t.topbar.pendingCleanup(startup.pendingCleanupCount) : ''}
      </p>}
      {notice && <div className={'notice ' + (notice.error ? 'error' : '')} role={notice.error ? 'alert' : 'status'}><span>{notice.text}</span>
        <button className="icon-button" onClick={() => setNotice(null)} aria-label={t.topbar.closeNotice}><CloseIcon size={15} /></button></div>}
      {server ? <>
        <ConnectionPanel key={server.id} server={server} snapshot={snapshot} traffic={store.traffic[server.id]} busy={busy}
          connect={() => void run(() => connect(server))}
          disconnect={() => void run(async () => {
            if (!snapshot?.operationId) return
            const report = await desktop.disconnect(server.id, snapshot.operationId)
            const warning = cleanupText(report, locale)
            if (warning) setNotice({ text: warning, error: true })
          })}
          edit={() => show('edit')} remove={() => show('delete')} forget={() => show('forget')}
          local={() => show('local')} diagnose={() => show('remote')}
          commands={() => show('commands', 'bash')} openIdeCommands={() => show('commands', 'ide')}
          openTools={() => show('tools')}
          enablePermitEnv={() => void run(async () => {
            if (!snapshot?.operationId) return
            const inspection = await desktop.enablePermitUserEnvironment(server.id, snapshot.operationId)
            setNotice({
              text: inspection.effectiveForPort
                ? t.connection.remoteEnvEnabledNotice
                : t.connection.remoteEnvEnabledPendingNotice,
            })
          })}
          setupKey={() => void run(async () => {
            if (!snapshot?.operationId) return
            const report = await desktop.setupSshKey(server.id, snapshot.operationId)
            await refreshAfterMutation()
            const base = t.connection.keySetupSuccessNotice(report.sshConfigAlias, report.keyPath, report.switchedToPrivateKey)
            setNotice({
              text: report.remoteForwardConflict ? `${base} ${t.connection.keySetupConflictWarning}` : base,
            })
          })} />
        <ActivityLog activity={store.activity.filter(entry => entry.serverId === server.id)}
          diagnostics={diagnostics.filter(run => !hiddenRuns.has(run.runId))} clear={() => {
            dispatch({ type: 'clearActivity' })
            setHiddenRuns(new Set([...hiddenRuns, ...diagnostics.map(run => run.runId)].slice(-128)))
          }} />
      </> : <section className="empty">
        <span className="empty-symbol"><BrandLogo size={24} /></span><h1>{t.empty.title}</h1>
        <p>{t.empty.description}</p>
        <div className="route-action">
          <button className="primary" onClick={() => show('add')}><PlusIcon size={15} />{t.empty.addServer}</button>
          <button className="secondary" onClick={() => show('import')}>{t.empty.importSshConfig}</button>
        </div>
      </section>}
    </main>
    <>
        {(modal?.kind === 'add' || (modal?.kind === 'edit' && modalServer)) && <ServerEditor
          key={modal.kind + (modalServer?.id ?? '')} defaults={settings.defaultProxy} active={modal.kind === 'edit' && isActive(modalServer && store.connections[modalServer.id])}
          server={modal.kind === 'edit' ? modalServer : undefined} close={close} save={async (draft, update) => {
            try {
              const saved = await desktop.save(draft, update, modal.kind === 'edit' ? modalServer : undefined)
              setSelected(saved.value.id); close(); cleanupNotice(saved, t.serverEditor.savedNotice)
              await refreshAfterMutation()
            } catch (err) { if (errorCode(err) === 'revisionConflict') await refreshAfterMutation(); throw err }
          }} />}
        {modal?.kind === 'credential' && modalServer && <CredentialDialog server={modalServer} close={close} submit={async (secret, remember) => {
          if (remember) {
            const saved = await desktop.save({ ...modalServer }, { kind: 'replace', secret }, modalServer)
            if (saved.cleanupPending) cleanupNotice(saved, t.credentialDialog.savedNotice)
            await refreshAfterMutation()
          }
          await connect(modalServer, remember ? undefined : secret)
          close()
        }} />}
        {(modal?.kind === 'delete' || modal?.kind === 'forget') && modalServer && <Dialog
          title={modal.kind === 'delete' ? t.confirmDialog.deleteTitle : t.confirmDialog.forgetTitle} close={close} busy={busy}>
          <p>{modal.kind === 'delete' ? t.confirmDialog.deleteMessage(modalServer.name) : t.confirmDialog.forgetMessage(modalServer.name)}</p>
          {notice?.error && <p className="notice error" role="alert">{notice.text}</p>}
          <footer className="dialog-actions"><button className="secondary" onClick={close} disabled={busy}>{t.common.cancel}</button>
            <button className="danger" disabled={busy} onClick={() => void run(async () => {
              try {
                if (modal.kind === 'delete') {
                  const result = await desktop.delete(modalServer)
                  cleanupNotice(result, cleanupText(result.value, locale) ?? t.confirmDialog.deletedNotice)
                } else cleanupNotice(await desktop.forget(modalServer), t.confirmDialog.forgottenNotice)
                close(); await refreshAfterMutation()
              } catch (err) {
                if (errorCode(err) === 'revisionConflict') await refreshAfterMutation()
                throw err
              }
            })}>{modal.kind === 'delete' ? t.confirmDialog.confirmDelete : t.confirmDialog.confirmForget}</button>
          </footer>
        </Dialog>}
        {(modal?.kind === 'local' || modal?.kind === 'remote') && modalServer && <DiagnosticsDialog
          key={modal.kind + modalServer.id + (modal.kind === 'remote' ? store.connections[modalServer.id]?.operationId : '')}
          mode={modal.kind} server={modalServer}
          operationId={store.connections[modalServer.id]?.state === 'connected' ? store.connections[modalServer.id].operationId : null}
          diagnostics={store.diagnostics} close={close} apply={value => dispatch({ type: 'diagnostic', value })} />}
        {modal?.kind === 'commands' && modalServer && <ProxyCommandsDialog serverId={modalServer.id} initialTab={modal.commandsTab} close={close} />}
        {modal?.kind === 'tools' && modalServer && <RemoteToolsDialog
          key={'tools-' + modalServer.id + '-' + (store.connections[modalServer.id]?.operationId ?? '')}
          server={modalServer}
          operationId={store.connections[modalServer.id]?.state === 'connected' ? store.connections[modalServer.id].operationId : null}
          close={close} />}
        {modal?.kind === 'settings' && <SettingsDialog current={settings} close={close} save={async draft => {
          try { await desktop.saveSettings(draft); close(); setNotice({ text: t.settings.savedNotice }); await refreshAfterMutation() }
          catch (err) { if (errorCode(err) === 'revisionConflict') await refreshAfterMutation(); throw err }
        }} />}
        {modal?.kind === 'import' && <SshConfigImportDialog defaults={settings.defaultProxy} close={close} onImported={async (count, firstId) => {
          if (firstId) setSelected(firstId)
          close()
          setNotice({ text: t.sshImport.importedNotice(count) })
          await refreshAfterMutation()
        }} />}
    </>
    {pending && <HostKeyDialog key={pending.requestId} pending={pending}
      close={() => setHandledKeys(current => new Set([...current, pending.requestId].slice(-64)))} />}
  </div>
}
