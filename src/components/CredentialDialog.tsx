import { useState } from 'react'
import type { FormEvent } from 'react'
import { describeError } from '../api/desktop'
import { useI18n } from '../i18n'
import type { Server } from '../types/contracts'
import { Dialog } from './Dialog'

export function CredentialDialog({ server, close, submit }: { server: Server; close: () => void; submit: (secret: string, remember: boolean) => Promise<void> }) {
  const { locale, t } = useI18n()
  const [secret, setSecret] = useState('')
  const [remember, setRemember] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  async function login(event: FormEvent) {
    event.preventDefault()
    setBusy(true); setError(null)
    const submitted = secret
    setSecret('')
    try { await submit(submitted, remember) } catch (err) { setError(describeError(err, undefined, locale)) }
    finally { setBusy(false) }
  }
  return <Dialog title={t.credentialDialog.title(server.name)} close={close} busy={busy}>
    <form onSubmit={login}>
      <label>{server.authMethod === 'password' ? t.serverEditor.sshPassword : t.serverEditor.keyPassphrase}
        <input type="password" autoComplete="off" required autoFocus value={secret} onChange={e => setSecret(e.target.value)} disabled={busy} />
      </label>
      <label className="checkbox"><input type="checkbox" checked={remember} onChange={e => setRemember(e.target.checked)} disabled={busy} /> {t.credentialDialog.saveToKeychain}</label>
      {error && <p role="alert" className="notice error">{error}</p>}
      <footer className="dialog-actions"><button type="button" className="secondary" onClick={close} disabled={busy}>{t.common.cancel}</button>
        <button className="primary" disabled={busy || !secret}>{busy ? t.credentialDialog.submitting : t.connection.connect}</button></footer>
    </form>
  </Dialog>
}
