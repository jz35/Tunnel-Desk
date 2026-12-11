import { useState } from 'react'
import { describeError, desktop } from '../api/desktop'
import { useI18n } from '../i18n'
import type { HostDecision, PendingHostKey } from '../types/contracts'
import { endpoint, timeLabel } from '../utils/format'
import { Dialog } from './Dialog'

export function HostKeyDialog({ pending, close }: { pending: PendingHostKey; close: () => void }) {
  const { locale, t } = useI18n()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const changed = Boolean(pending.oldFingerprint)
  async function decide(decision: HostDecision) {
    setBusy(true); setError(null)
    try { await desktop.confirm(pending, decision); close() }
    catch (err) { setError(describeError(err, t.hostKey.confirmFailedFallback, locale)); setBusy(false) }
  }
  return <Dialog title={changed ? t.hostKey.changedTitle : t.hostKey.confirmTitle} close={() => void decide('reject')} busy={busy}>
    <p className={changed ? 'notice error' : 'muted'}>{t.hostKey.warning}</p>
    <dl className="fingerprints">
      <div><dt>{t.hostKey.server}</dt><dd>{endpoint(pending.host, pending.port)}</dd></div>
      <div><dt>{t.hostKey.algorithm}</dt><dd>{pending.algorithm}</dd></div>
      {changed && <div><dt>{t.hostKey.oldFingerprint}</dt><dd>{pending.oldFingerprint}</dd></div>}
      <div><dt>{changed ? t.hostKey.newFingerprint : t.hostKey.fingerprint}</dt><dd>{pending.fingerprint}</dd></div>
      <div><dt>{t.hostKey.expiresAt}</dt><dd>{timeLabel(pending.expiresAt, locale)}</dd></div>
    </dl>
    {error && <p role="alert" className="notice error">{error}</p>}
    <footer className="dialog-actions">
      <button className="secondary" onClick={() => void decide('reject')} disabled={busy}>{t.hostKey.reject}</button>
      {changed ? <button className="danger" onClick={() => void decide('replaceTrusted')} disabled={busy}>{t.hostKey.replaceTrusted}</button>
        : <><button className="secondary" onClick={() => void decide('acceptOnce')} disabled={busy}>{t.hostKey.acceptOnce}</button>
          <button className="primary" onClick={() => void decide('acceptAndRemember')} disabled={busy}>{t.hostKey.acceptAndRemember}</button></>}
    </footer>
  </Dialog>
}
