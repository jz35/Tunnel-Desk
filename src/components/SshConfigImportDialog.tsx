import { useEffect, useState } from 'react'
import type { FormEvent } from 'react'
import { describeError, desktop } from '../api/desktop'
import { useI18n } from '../i18n'
import type { ProxyConfig, ServerDraft, SshConfigEntry } from '../types/contracts'
import { Dialog } from './Dialog'

type Props = {
  defaults: ProxyConfig
  close: () => void
  onImported: (count: number, firstId?: string) => Promise<void>
}

export function SshConfigImportDialog({ defaults, close, onImported }: Props) {
  const { locale, t } = useI18n()
  const [path, setPath] = useState('')
  const [entries, setEntries] = useState<SshConfigEntry[]>([])
  const [selected, setSelected] = useState<Set<string>>(new Set())
  const [fallbackUser, setFallbackUser] = useState('')
  const [useAgentFallback, setUseAgentFallback] = useState(false)
  const [startPort, setStartPort] = useState(17892)
  const [scanning, setScanning] = useState(true)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)

  async function scan(customPath?: string) {
    setScanning(true)
    setError(null)
    try {
      const list = await desktop.scanSshConfig(customPath?.trim() || undefined)
      setEntries(list)
      setSelected(new Set(list.filter(item => !item.alreadyExists).map(item => item.alias)))
    } catch (err) {
      setError(describeError(err, t.sshImport.scanFailedFallback, locale))
      setEntries([])
      setSelected(new Set())
    } finally {
      setScanning(false)
    }
  }

  useEffect(() => {
    void scan()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  function toggle(alias: string) {
    setSelected(current => {
      const next = new Set(current)
      if (next.has(alias)) next.delete(alias)
      else next.add(alias)
      return next
    })
  }

  async function submit(event: FormEvent) {
    event.preventDefault()
    setError(null)
    const chosen = entries.filter(item => selected.has(item.alias))
    if (chosen.length === 0) return

    if (!Number.isInteger(startPort) || startPort < 1024 || startPort + chosen.length - 1 > 65535) {
      setError(t.sshImport.portRangeError)
      return
    }
    const fallback = fallbackUser.trim()
    for (const item of chosen) {
      if (!item.username && !fallback) {
        setError(t.sshImport.missingUsernameError(item.alias))
        return
      }
    }

    setBusy(true)
    let succeeded = 0
    let firstId: string | undefined
    let firstError = ''
    for (let i = 0; i < chosen.length; i += 1) {
      const item = chosen[i]
      const draft: ServerDraft = {
        name: item.alias.slice(0, 80),
        host: item.host,
        sshPort: item.sshPort,
        username: item.username ?? fallback,
        authMethod: item.keyPath ? 'privateKey' : useAgentFallback ? 'agent' : 'password',
        keyPath: item.keyPath,
        jumpHost: item.jumpSuggestion
          ? {
              host: item.jumpSuggestion.host,
              sshPort: item.jumpSuggestion.sshPort,
              username: item.jumpSuggestion.username ?? (item.username ?? fallback),
              authMethod: item.jumpSuggestion.keyPath ? 'privateKey' : 'agent',
              keyPath: item.jumpSuggestion.keyPath,
            }
          : null,
        proxy: defaults,
        remotePort: startPort + i,
        autoReconnect: true,
        syncRemoteEnv: false,
        autoSetupSshKey: false,
      }
      try {
        const saved = await desktop.save(draft, { kind: 'keep' })
        succeeded += 1
        if (!firstId) firstId = saved.value.id
      } catch (err) {
        if (!firstError) firstError = describeError(err, undefined, locale)
      }
    }
    setBusy(false)

    if (succeeded > 0 && !firstError) {
      await onImported(succeeded, firstId)
      return
    }
    if (succeeded > 0) {
      setError(t.sshImport.partialError(succeeded, chosen.length - succeeded, firstError))
      await scan(path)
    } else if (firstError) {
      setError(firstError)
    }
  }

  return (
    <Dialog title={t.sshImport.title} close={close} busy={busy}>
      <p className="muted">{t.sshImport.description}</p>
      <form onSubmit={submit}>
        <label className="import-path-label">{t.sshImport.customPath}
          <span className="input-row">
            <input
              value={path}
              onChange={e => setPath(e.target.value)}
              placeholder={t.sshImport.customPathPlaceholder}
              disabled={busy || scanning}
            />
            <button type="button" className="secondary" onClick={() => void scan(path)} disabled={busy || scanning}>
              {scanning ? t.sshImport.scanning : t.sshImport.rescan}
            </button>
          </span>
        </label>

        {scanning ? <p role="status">{t.sshImport.scanning}</p>
          : entries.length === 0 ? <p className="muted">{t.sshImport.empty}</p>
          : <>
            <div className="import-toolbar">
              <button type="button" className="text-button" onClick={() => setSelected(new Set(entries.filter(i => !i.alreadyExists).map(i => i.alias)))} disabled={busy}>
                {t.sshImport.selectAll}
              </button>
              <button type="button" className="text-button" onClick={() => setSelected(new Set())} disabled={busy}>
                {t.sshImport.clearSelection}
              </button>
            </div>
            <ul className="import-list">
              {entries.map(item => (
                <li key={item.alias} className="import-item">
                  <label className="checkbox import-checkbox">
                    <input
                      type="checkbox"
                      checked={selected.has(item.alias)}
                      onChange={() => toggle(item.alias)}
                      disabled={busy}
                    />
                    <span className="import-meta">
                      <span className="import-title-row">
                        <strong>{item.alias}</strong>
                        {item.alreadyExists && <span className="proto-badge">{t.sshImport.alreadyAdded}</span>}
                        {item.proxyJump && <span className="proto-badge">{t.sshImport.jumpBadge(item.proxyJump)}</span>}
                      </span>
                      <small className="mono">{item.username ? `${item.username}@` : ''}{item.host}:{item.sshPort}</small>
                    </span>
                  </label>
                </li>
              ))}
            </ul>
            <div className="fields">
              <label>{t.sshImport.fallbackUsername}
                <input value={fallbackUser} onChange={e => setFallbackUser(e.target.value)} placeholder={t.sshImport.fallbackUsernamePlaceholder} disabled={busy} />
              </label>
              <label>{t.sshImport.startingRemotePort}
                <input type="number" min="1024" max="65535" value={startPort || ''} onChange={e => setStartPort(e.target.valueAsNumber)} disabled={busy} />
              </label>
            </div>
            <label className="checkbox">
              <input type="checkbox" checked={useAgentFallback} onChange={e => setUseAgentFallback(e.target.checked)} disabled={busy} />
              {t.sshImport.useAgentFallback}
            </label>
          </>}

        {error && <p role="alert" className="notice error">{error}</p>}
        <footer className="dialog-actions">
          <button type="button" className="secondary" onClick={close} disabled={busy}>{t.common.cancel}</button>
          <button className="primary" disabled={busy || scanning || selected.size === 0}>
            {busy ? t.sshImport.importing : t.sshImport.importSelected(selected.size)}
          </button>
        </footer>
      </form>
    </Dialog>
  )
}
