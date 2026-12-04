import { useState } from 'react'
import type { FormEvent } from 'react'
import { describeError } from '../api/desktop'
import type { ProxyConfig, Settings } from '../types/contracts'
import { validateSettings } from '../utils/validation'
import { Dialog } from './Dialog'

export function SettingsDialog({ current, close, save }: { current: Settings; close: () => void; save: (settings: Settings) => Promise<void> }) {
  const [draft, setDraft] = useState(current)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  function updateProxy(proxy: Partial<ProxyConfig>) {
    setDraft(value => ({ ...value, defaultProxy: { ...value.defaultProxy, ...proxy } }))
  }
  async function submit(event: FormEvent) {
    event.preventDefault()
    setError(null)
    let normalized: Settings
    try { normalized = validateSettings({ ...draft, revision: current.revision }) }
    catch (err) { setError((err as Error).message); return }
    setBusy(true)
    try { await save(normalized) } catch (err) { setError(describeError(err, '保存偏好失败。')) }
    finally { setBusy(false) }
  }
  return <Dialog title="偏好设置" close={close} busy={busy}>
    <form onSubmit={submit}>
      <fieldset disabled={busy}><legend className="sr-only">默认代理与诊断</legend>
        <div className="fields">
          <label>默认代理地址<input value={draft.defaultProxy.loopbackHost} onChange={event => updateProxy({ loopbackHost: event.target.value })} required /></label>
          <label>默认代理端口<input type="number" min="1" max="65535" value={draft.defaultProxy.port || ''} onChange={event => updateProxy({ port: event.target.valueAsNumber })} required /></label>
        </div>
        <label>默认代理协议<select value={draft.defaultProxy.protocol} onChange={event => updateProxy({ protocol: event.target.value === 'socks5' ? 'socks5' : 'http' })}>
          <option value="http">HTTP</option><option value="socks5">SOCKS5</option></select></label>
        <label>HTTPS 诊断目标<input type="url" value={draft.diagnosticUrl} onChange={event => setDraft(value => ({ ...value, diagnosticUrl: event.target.value }))} required /></label>
      </fieldset>
      {error && <p className="notice error" role="alert">{error}</p>}
      <footer className="dialog-actions"><button className="secondary" type="button" onClick={close} disabled={busy}>取消</button>
        <button className="primary" disabled={busy}>{busy ? '正在保存…' : '保存偏好'}</button></footer>
    </form>
  </Dialog>
}
