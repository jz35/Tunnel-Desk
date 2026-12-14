import { useState } from 'react'
import type { FormEvent } from 'react'
import { describeError, desktop } from '../api/desktop'
import { useI18n } from '../i18n'
import type { CredentialUpdate, DetectedProxy, JumpHostConfig, ProxyConfig, Server, ServerDraft } from '../types/contracts'
import { validateDraft } from '../utils/validation'
import { Dialog } from './Dialog'

type Props = { server?: Server; defaults: ProxyConfig; active: boolean; close: () => void
  save: (draft: ServerDraft, update: CredentialUpdate) => Promise<void> }
function initialDraft(server: Server | undefined, proxy: ProxyConfig): ServerDraft {
  if (server) {
    const {
      name, host, sshPort, username, authMethod, keyPath, jumpHost, remotePort,
      autoReconnect, syncRemoteEnv, autoSetupSshKey,
    } = server
    return {
      name, host, sshPort, username, authMethod, keyPath, jumpHost, remotePort,
      autoReconnect, syncRemoteEnv, autoSetupSshKey, proxy: server.proxy,
    }
  }
  return { name: '', host: '', sshPort: 22, username: '', authMethod: 'privateKey',
    keyPath: null, jumpHost: null, proxy, remotePort: 17892, autoReconnect: true,
    syncRemoteEnv: false, autoSetupSshKey: false }
}

export function ServerEditor({ server, defaults, active, close, save }: Props) {
  const { locale, t } = useI18n()
  const [draft, set] = useState(() => initialDraft(server, defaults))
  const [method, setMethod] = useState<'keep' | 'replace' | 'forget'>('keep')
  const [secret, setSecret] = useState('')
  const [busy, setBusy] = useState(false)
  const [detecting, setDetecting] = useState(false)
  const [detected, setDetected] = useState<DetectedProxy[] | null>(null)
  const [error, setError] = useState<string | null>(null)
  const change = <K extends keyof ServerDraft>(key: K, value: ServerDraft[K]) => set(old => ({ ...old, [key]: value }))
  const setProxy = (patch: Partial<ProxyConfig>) => set(old => ({ ...old, proxy: { ...old.proxy, ...patch } }))
  const setJump = (patch: Partial<JumpHostConfig>) => set(old => old.jumpHost ? ({ ...old, jumpHost: { ...old.jumpHost, ...patch } }) : old)
  const toggleJump = (enabled: boolean) => change('jumpHost', enabled ? (draft.jumpHost ?? { host: '', sshPort: 22, username: '', authMethod: 'agent', keyPath: null }) : null)
  async function submit(event: FormEvent) {
    event.preventDefault()
    setError(null)
    let input: ServerDraft
    try { input = validateDraft(draft, locale) } catch (err) { setError((err as Error).message); return }
    const effectiveMethod = input.authMethod === 'agent'
      ? (server?.hasSavedCredential ? 'forget' : 'keep')
      : method
    if (effectiveMethod === 'replace' && !secret) { setError(t.serverEditor.enterCredentialError); return }
    const update: CredentialUpdate = effectiveMethod === 'replace' ? { kind: 'replace', secret } : { kind: effectiveMethod }
    setBusy(true)
    setSecret('')
    try { await save(input, update) } catch (err) { setError(describeError(err, t.serverEditor.saveFailedFallback, locale)) }
    finally { setBusy(false) }
  }
  async function chooseKey(onChoose: (path: string) => void, title: string) {
    try {
      const path = await desktop.chooseKey(title)
      if (typeof path === 'string') onChoose(path)
    } catch { setError(t.serverEditor.chooseKeyError) }
  }
  async function detectProxies() {
    setError(null); setDetecting(true)
    try { setDetected(await desktop.detectProxies()) }
    catch (err) { setError(describeError(err, t.serverEditor.detectFailedFallback, locale)) }
    finally { setDetecting(false) }
  }
  return <Dialog title={server ? t.serverEditor.editTitle : t.serverEditor.addTitle} close={close} busy={busy}>
    <form onSubmit={submit}>
      <label>{t.serverEditor.nameLabel}<input autoFocus required value={draft.name} onChange={e => change('name', e.target.value)} disabled={busy} /></label>
      <fieldset disabled={busy || active}>
        <legend className="sr-only">{t.serverEditor.connectionConfigLegend}</legend>
        <div className="fields address-fields">
          <label>{t.serverEditor.sshHost}<input required value={draft.host} onChange={e => change('host', e.target.value)} placeholder={t.serverEditor.sshHostPlaceholder} /></label>
          <label>{t.serverEditor.sshPort}<input required type="number" min="1" max="65535" value={draft.sshPort || ''} onChange={e => change('sshPort', e.target.valueAsNumber)} /></label>
        </div>
        <div className="fields">
          <label>{t.serverEditor.username}<input required value={draft.username} onChange={e => change('username', e.target.value)} /></label>
          <label>{t.serverEditor.authMethod}<select value={draft.authMethod} onChange={e => {
            const next = e.target.value === 'password' ? 'password' : e.target.value === 'agent' ? 'agent' : 'privateKey'
            change('authMethod', next)
            change('keyPath', null); setSecret('')
            if (next !== 'password') change('autoSetupSshKey', false)
            setMethod(next === 'agent' && server?.hasSavedCredential ? 'forget' : 'keep')
          }}><option value="privateKey">{t.connection.authPrivateKey}</option><option value="agent">{t.connection.authAgent}</option><option value="password">{t.connection.authPassword}</option></select></label>
        </div>
        {draft.authMethod === 'privateKey' && <label>{t.serverEditor.privateKeyPath}
          <span className="input-row"><input value={draft.keyPath ?? ''} onChange={e => change('keyPath', e.target.value)} />
            <button className="secondary" type="button" onClick={() => void chooseKey(path => change('keyPath', path), t.serverEditor.chooseKeyTitle)}>{t.common.choose}</button></span>
        </label>}
        {draft.authMethod === 'agent' && <p className="field-hint">{t.serverEditor.agentHint}</p>}
        <label className="checkbox"><input type="checkbox" checked={draft.jumpHost !== null} onChange={e => toggleJump(e.target.checked)} /> {t.serverEditor.enableJumpHost}</label>
        {draft.jumpHost && <div className="jump-host-box">
          <div className="fields address-fields">
            <label>{t.serverEditor.jumpHost}<input required value={draft.jumpHost.host} onChange={e => setJump({ host: e.target.value })} placeholder={t.serverEditor.sshHostPlaceholder} /></label>
            <label>{t.serverEditor.jumpPort}<input required type="number" min="1" max="65535" value={draft.jumpHost.sshPort || ''} onChange={e => setJump({ sshPort: e.target.valueAsNumber })} /></label>
          </div>
          <div className="fields">
            <label>{t.serverEditor.jumpUsername}<input required value={draft.jumpHost.username} onChange={e => setJump({ username: e.target.value })} /></label>
            <label>{t.serverEditor.jumpAuthMethod}<select value={draft.jumpHost.authMethod} onChange={e => {
              const next = e.target.value === 'privateKey' ? 'privateKey' : 'agent'
              setJump({ authMethod: next, keyPath: null })
            }}><option value="agent">{t.connection.authAgent}</option><option value="privateKey">{t.connection.authPrivateKey}</option></select></label>
          </div>
          {draft.jumpHost.authMethod === 'privateKey' && <label>{t.serverEditor.jumpKeyPath}
            <span className="input-row"><input value={draft.jumpHost.keyPath ?? ''} onChange={e => setJump({ keyPath: e.target.value })} />
              <button className="secondary" type="button" onClick={() => void chooseKey(path => setJump({ keyPath: path }), t.serverEditor.chooseJumpKeyTitle)}>{t.common.choose}</button></span>
          </label>}
          <p className="field-hint">{t.serverEditor.jumpHint}</p>
        </div>}
        <div className="fields">
          <label>{t.serverEditor.localProxyHost}<input required value={draft.proxy.loopbackHost} onChange={e => setProxy({ loopbackHost: e.target.value })} /></label>
          <label>{t.serverEditor.localProxyPort}<input required type="number" min="1" max="65535" value={draft.proxy.port || ''} onChange={e => setProxy({ port: e.target.valueAsNumber })} /></label>
          <label>{t.serverEditor.proxyProtocol}<select value={draft.proxy.protocol} onChange={e => setProxy({ protocol: e.target.value === 'socks5' ? 'socks5' : 'http' })}><option value="http">HTTP</option><option value="socks5">SOCKS5</option></select></label>
          <label>{t.serverEditor.remotePort}<input required type="number" min="1024" max="65535" value={draft.remotePort || ''} onChange={e => change('remotePort', e.target.valueAsNumber)} /></label>
        </div>
        <div className="proxy-detect-row">
          <button className="secondary" type="button" onClick={() => void detectProxies()} disabled={detecting}>
            {detecting ? t.serverEditor.detectingProxies : t.serverEditor.detectProxies}
          </button>
          {detected && detected.length === 0 && <span className="field-hint">{t.serverEditor.noProxiesFound}</span>}
          {detected && detected.length > 0 && <div className="proxy-pills">
            {detected.map(item => (
              <button
                key={`${item.port}-${item.protocol}`}
                type="button"
                className="proxy-pill"
                onClick={() => setProxy({ loopbackHost: item.loopbackHost, port: item.port, protocol: item.protocol })}
              >
                {item.label} · {item.port} ({item.protocol.toUpperCase()})
              </button>
            ))}
          </div>}
        </div>
        <label className="checkbox"><input type="checkbox" checked={draft.autoReconnect} onChange={e => change('autoReconnect', e.target.checked)} /> {t.serverEditor.autoReconnect}</label>
        <label className="checkbox"><input type="checkbox" checked={draft.syncRemoteEnv} onChange={e => change('syncRemoteEnv', e.target.checked)} /> {t.serverEditor.syncRemoteEnv}</label>
        <p className="field-hint">{t.serverEditor.syncRemoteEnvHint}</p>
        {draft.authMethod === 'password' && <>
          <label className="checkbox"><input type="checkbox" checked={draft.autoSetupSshKey} onChange={e => change('autoSetupSshKey', e.target.checked)} /> {t.serverEditor.autoSetupSshKey}</label>
          <p className="field-hint">{t.serverEditor.autoSetupSshKeyHint}</p>
        </>}
        {draft.authMethod !== 'agent' && <>
          <label>{t.serverEditor.credential}<select value={method} onChange={e => {
            setMethod(e.target.value as typeof method); setSecret('')
          }}>
            <option value="keep">{server?.hasSavedCredential ? t.serverEditor.keepSaved : t.serverEditor.dontSave}</option>
            <option value="replace">{server?.hasSavedCredential ? t.serverEditor.replaceSaved : t.serverEditor.saveToKeychain}</option>
            {server?.hasSavedCredential && <option value="forget">{t.serverEditor.forgetSaved}</option>}
          </select></label>
          {method === 'replace' && <label>{draft.authMethod === 'password' ? t.serverEditor.sshPassword : t.serverEditor.keyPassphrase}
            <input type="password" autoComplete="off" required value={secret} onChange={e => setSecret(e.target.value)} /></label>}
        </>}
      </fieldset>
      {active && <p className="muted">{t.serverEditor.activeEditNote}</p>}
      {error && <p className="notice error" role="alert">{error}</p>}
      <footer className="dialog-actions"><button className="secondary" type="button" onClick={close} disabled={busy}>{t.common.cancel}</button><button className="primary" disabled={busy}>{busy ? t.common.saving : t.serverEditor.saveButton}</button></footer>
    </form>
  </Dialog>
}
