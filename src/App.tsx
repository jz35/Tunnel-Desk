import { useEffect, useState } from 'react'
import { describeError, desktop, errorCode } from './api/desktop'
import { ActivityLog } from './components/ActivityLog'
import { ConnectionPanel } from './components/ConnectionPanel'
import { CredentialDialog } from './components/CredentialDialog'
import { DiagnosticsDialog } from './components/DiagnosticsDialog'
import { Dialog } from './components/Dialog'
import { HostKeyDialog } from './components/HostKeyDialog'
import { BrandLogo, CloseIcon, PlusIcon, PowerIcon } from './components/Icons'
import { ProxyCommandsDialog } from './components/ProxyCommandsDialog'
import { ServerEditor } from './components/ServerEditor'
import { ServerSidebar } from './components/ServerSidebar'
import { SettingsDialog } from './components/SettingsDialog'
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

type Panel = 'add' | 'edit' | 'delete' | 'forget' | 'credential' | 'local' | 'remote' | 'commands' | 'settings'
type Notice = { text: string; error?: boolean }
type Modal = { kind: Panel; serverId?: string }

export function App() {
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

  function show(kind: Panel) { setModal({ kind, serverId: server?.id }) }
  function close() { setModal(null) }
  function cleanupNotice(result: Mutation<unknown>, text: string) {
    setNotice({ text: result.cleanupPending ? text + ' 系统凭据清理待处理。' : text, error: result.cleanupPending })
  }
  async function refreshAfterMutation() {
    try { await refresh() } catch { setNotice({ text: '操作已保存，但界面刷新失败。请重试同步。', error: true }) }
  }
  async function run(action: () => Promise<void>) {
    setBusy(true); setNotice(null)
    try { await action() } catch (err) { setNotice({ text: describeError(err), error: true }) }
    finally { setBusy(false) }
  }
  async function connect(target: Server, secret?: string) {
    await desktop.connect(target.id, secret)
    try { dispatch({ type: 'connection', value: await desktop.snapshot(target.id) }) }
    catch { void refresh().catch(() => {}) }
  }

  if (!store.catalog || shutdown !== 'running') return <main className="boot">
    <div className="brand-mark"><BrandLogo size={20} /></div><h1>TunnelDesk</h1>
    {shutdown === 'closing' ? <p role="status">正在关闭隧道和本地数据…</p>
      : shutdown === 'failed' ? <p className="notice error" role="alert">部分资源仍在清理。请稍后再次从托盘退出。</p>
      : startupError ? <><p className="notice error" role="alert">{startupError}</p><button className="secondary" onClick={restart}>重试</button></>
      : <p role="status">正在加载服务器…</p>}
  </main>
  const { settings, startup } = store.catalog
  const anyActive = Object.values(store.connections).some(isActive)
  return <div className="workspace">
    <ServerSidebar servers={servers} connections={store.connections} selected={server?.id} theme={theme} toggleTheme={toggleTheme} select={setSelected} add={() => show('add')} settings={() => show('settings')} />
    <main className="main">
      <div className="topbar">
        <span className="topbar-title">SSH 反向转发 <span className="topbar-badge">Reverse Tunnel</span></span>
        {anyActive && <button className="secondary danger-text" disabled={busy} onClick={() => void run(async () => {
          const reports = await desktop.disconnectAll()
          const issues = reports.flatMap(({ serverId, error, report }) => {
            const reason = error ? describeError(error) : cleanupText(report)
            return reason ? [(servers.find(item => item.id === serverId)?.name ?? '服务器') + '：' + reason] : []
          })
          setNotice({ text: issues.length ? issues.join(' ') : '已断开全部连接。', error: Boolean(issues.length) })
        })}><PowerIcon size={14} />断开全部</button>}
      </div>
      {startupError && <div className="notice error" role="alert">{startupError} <button className="text-button" onClick={restart}>重新同步</button></div>}
      {(startup.credentialError || startup.pendingCleanupCount > 0) && <p className="notice" role="status">
        {startup.credentialError ? '系统凭据库不可用。' : ''}{startup.pendingCleanupCount > 0 ? '有 ' + startup.pendingCleanupCount + ' 条凭据等待清理。' : ''}
      </p>}
      {notice && <div className={'notice ' + (notice.error ? 'error' : '')} role={notice.error ? 'alert' : 'status'}><span>{notice.text}</span>
        <button className="icon-button" onClick={() => setNotice(null)} aria-label="关闭提示"><CloseIcon size={15} /></button></div>}
      {server ? <>
        <ConnectionPanel key={server.id} server={server} snapshot={snapshot} busy={busy}
          connect={() => void run(() => connect(server))}
          disconnect={() => void run(async () => {
            if (!snapshot?.operationId) return
            const report = await desktop.disconnect(server.id, snapshot.operationId)
            const warning = cleanupText(report)
            if (warning) setNotice({ text: warning, error: true })
          })}
          edit={() => show('edit')} remove={() => show('delete')} forget={() => show('forget')}
          local={() => show('local')} diagnose={() => show('remote')} commands={() => show('commands')} />
        <ActivityLog activity={store.activity.filter(entry => entry.serverId === server.id)}
          diagnostics={diagnostics.filter(run => !hiddenRuns.has(run.runId))} clear={() => {
            dispatch({ type: 'clearActivity' })
            setHiddenRuns(new Set([...hiddenRuns, ...diagnostics.map(run => run.runId)].slice(-128)))
          }} />
      </> : <section className="empty">
        <span className="empty-symbol"><BrandLogo size={24} /></span><h1>添加第一台服务器</h1>
        <p>通过 SSH 反向隧道，将远端服务器的代理请求安全转发到这台电脑。</p>
        <button className="primary" onClick={() => show('add')}><PlusIcon size={15} />添加服务器</button>
      </section>}
    </main>
    <>
        {(modal?.kind === 'add' || (modal?.kind === 'edit' && modalServer)) && <ServerEditor
          key={modal.kind + (modalServer?.id ?? '')} defaults={settings.defaultProxy} active={modal.kind === 'edit' && isActive(modalServer && store.connections[modalServer.id])}
          server={modal.kind === 'edit' ? modalServer : undefined} close={close} save={async (draft, update) => {
            try {
              const saved = await desktop.save(draft, update, modal.kind === 'edit' ? modalServer : undefined)
              setSelected(saved.value.id); close(); cleanupNotice(saved, '服务器配置已保存。')
              await refreshAfterMutation()
            } catch (err) { if (errorCode(err) === 'revisionConflict') await refreshAfterMutation(); throw err }
          }} />}
        {modal?.kind === 'credential' && modalServer && <CredentialDialog server={modalServer} close={close} submit={async (secret, remember) => {
          if (remember) {
            const saved = await desktop.save({ ...modalServer }, { kind: 'replace', secret }, modalServer)
            if (saved.cleanupPending) cleanupNotice(saved, '凭据已保存。')
            await refreshAfterMutation()
          }
          await connect(modalServer, remember ? undefined : secret)
          close()
        }} />}
        {(modal?.kind === 'delete' || modal?.kind === 'forget') && modalServer && <Dialog
          title={modal.kind === 'delete' ? '删除服务器' : '移除已保存凭据'} close={close} busy={busy}>
          <p>{modal.kind === 'delete' ? '将删除「' + modalServer.name + '」的配置和已保存凭据，并先断开该服务器的活动隧道。'
            : '下次连接「' + modalServer.name + '」时，可能需要重新输入凭据。'}</p>
          {notice?.error && <p className="notice error" role="alert">{notice.text}</p>}
          <footer className="dialog-actions"><button className="secondary" onClick={close} disabled={busy}>取消</button>
            <button className="danger" disabled={busy} onClick={() => void run(async () => {
              try {
                if (modal.kind === 'delete') {
                  const result = await desktop.delete(modalServer)
                  cleanupNotice(result, cleanupText(result.value) ?? '已删除服务器。')
                } else cleanupNotice(await desktop.forget(modalServer), '已移除保存的凭据。')
                close(); await refreshAfterMutation()
              } catch (err) {
                if (errorCode(err) === 'revisionConflict') await refreshAfterMutation()
                throw err
              }
            })}>确认{modal.kind === 'delete' ? '删除' : '移除'}</button>
          </footer>
        </Dialog>}
        {(modal?.kind === 'local' || modal?.kind === 'remote') && modalServer && <DiagnosticsDialog
          key={modal.kind + modalServer.id + (modal.kind === 'remote' ? store.connections[modalServer.id]?.operationId : '')}
          mode={modal.kind} server={modalServer}
          operationId={store.connections[modalServer.id]?.state === 'connected' ? store.connections[modalServer.id].operationId : null}
          diagnostics={store.diagnostics} close={close} apply={value => dispatch({ type: 'diagnostic', value })} />}
        {modal?.kind === 'commands' && modalServer && <ProxyCommandsDialog serverId={modalServer.id} close={close} />}
        {modal?.kind === 'settings' && <SettingsDialog current={settings} close={close} save={async draft => {
          try { await desktop.saveSettings(draft); close(); setNotice({ text: '偏好已保存。' }); await refreshAfterMutation() }
          catch (err) { if (errorCode(err) === 'revisionConflict') await refreshAfterMutation(); throw err }
        }} />}
    </>
    {pending && <HostKeyDialog key={pending.requestId} pending={pending}
      close={() => setHandledKeys(current => new Set([...current, pending.requestId].slice(-64)))} />}
  </div>
}
