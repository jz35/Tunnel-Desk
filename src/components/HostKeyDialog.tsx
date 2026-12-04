import { useState } from 'react'
import { describeError, desktop } from '../api/desktop'
import type { HostDecision, PendingHostKey } from '../types/contracts'
import { endpoint, timeLabel } from '../utils/format'
import { Dialog } from './Dialog'

export function HostKeyDialog({ pending, close }: { pending: PendingHostKey; close: () => void }) {
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const changed = Boolean(pending.oldFingerprint)
  async function decide(decision: HostDecision) {
    setBusy(true); setError(null)
    try { await desktop.confirm(pending, decision); close() }
    catch (error) { setError(describeError(error, '无法处理这次指纹确认。')); setBusy(false) }
  }
  return <Dialog title={changed ? '服务器主机指纹已变更' : '确认服务器主机指纹'} close={() => void decide('reject')} busy={busy}>
    <p className={changed ? 'notice error' : 'muted'}>请先从可信渠道核对指纹。确认后才会向服务器提交登录凭据。</p>
    <dl className="fingerprints">
      <div><dt>服务器</dt><dd>{endpoint(pending.host, pending.port)}</dd></div>
      <div><dt>算法</dt><dd>{pending.algorithm}</dd></div>
      {changed && <div><dt>旧指纹</dt><dd>{pending.oldFingerprint}</dd></div>}
      <div><dt>{changed ? '新指纹' : '指纹'}</dt><dd>{pending.fingerprint}</dd></div>
      <div><dt>确认截止</dt><dd>{timeLabel(pending.expiresAt)}</dd></div>
    </dl>
    {error && <p role="alert" className="notice error">{error}</p>}
    <footer className="dialog-actions">
      <button className="secondary" onClick={() => void decide('reject')} disabled={busy}>拒绝</button>
      {changed ? <button className="danger" onClick={() => void decide('replaceTrusted')} disabled={busy}>替换已保存指纹</button>
        : <><button className="secondary" onClick={() => void decide('acceptOnce')} disabled={busy}>仅本次信任</button>
          <button className="primary" onClick={() => void decide('acceptAndRemember')} disabled={busy}>保存并信任</button></>}
    </footer>
  </Dialog>
}
