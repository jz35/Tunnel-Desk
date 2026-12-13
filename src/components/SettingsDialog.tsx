import { useState } from 'react'
import type { FormEvent } from 'react'
import { describeError } from '../api/desktop'
import { useI18n } from '../i18n'
import type { LocalePreference } from '../i18n'
import type { ProxyConfig, Settings } from '../types/contracts'
import { validateSettings } from '../utils/validation'
import { Dialog } from './Dialog'

export function SettingsDialog({ current, close, save }: { current: Settings; close: () => void; save: (settings: Settings) => Promise<void> }) {
  const { locale, preference, setPreference, t } = useI18n()
  const [draft, setDraft] = useState(current)
  const [selectedLang, setSelectedLang] = useState<LocalePreference>(preference)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  function updateProxy(proxy: Partial<ProxyConfig>) {
    setDraft(value => ({ ...value, defaultProxy: { ...value.defaultProxy, ...proxy } }))
  }
  async function submit(event: FormEvent) {
    event.preventDefault()
    setError(null)
    let normalized: Settings
    try { normalized = validateSettings({ ...draft, revision: current.revision }, locale) }
    catch (err) { setError((err as Error).message); return }
    setPreference(selectedLang)
    setBusy(true)
    try { await save(normalized) } catch (err) { setError(describeError(err, t.settings.saveFailedFallback, locale)) }
    finally { setBusy(false) }
  }
  return <Dialog title={t.settings.title} close={close} busy={busy}>
    <form onSubmit={submit}>
      <fieldset disabled={busy}><legend className="sr-only">{t.settings.legend}</legend>
        <label>{t.settings.language}
          <select value={selectedLang} onChange={event => setSelectedLang(event.target.value as LocalePreference)}>
            <option value="system">{t.settings.languageSystem}</option>
            <option value="zh-CN">{t.settings.languageZh}</option>
            <option value="en-US">{t.settings.languageEn}</option>
          </select>
        </label>
        <div className="fields">
          <label>{t.settings.defaultProxyHost}<input value={draft.defaultProxy.loopbackHost} onChange={event => updateProxy({ loopbackHost: event.target.value })} required /></label>
          <label>{t.settings.defaultProxyPort}<input type="number" min="1" max="65535" value={draft.defaultProxy.port || ''} onChange={event => updateProxy({ port: event.target.valueAsNumber })} required /></label>
        </div>
        <label>{t.settings.defaultProxyProtocol}<select value={draft.defaultProxy.protocol} onChange={event => updateProxy({ protocol: event.target.value === 'socks5' ? 'socks5' : 'http' })}>
          <option value="http">HTTP</option><option value="socks5">SOCKS5</option></select></label>
        <label>{t.settings.diagnosticUrl}<input type="url" value={draft.diagnosticUrl} onChange={event => setDraft(value => ({ ...value, diagnosticUrl: event.target.value }))} required /></label>
        <label>{t.settings.noProxy}
          <input value={draft.noProxy} onChange={event => setDraft(value => ({ ...value, noProxy: event.target.value }))} placeholder={t.settings.noProxyPlaceholder} />
          <small className="field-hint">{t.settings.noProxyHint}</small>
        </label>
      </fieldset>
      {error && <p className="notice error" role="alert">{error}</p>}
      <footer className="dialog-actions"><button className="secondary" type="button" onClick={close} disabled={busy}>{t.common.cancel}</button>
        <button className="primary" disabled={busy}>{busy ? t.common.saving : t.settings.saveButton}</button></footer>
    </form>
  </Dialog>
}
