import { useState } from 'react'
import { describeError, desktop } from '../api/desktop'
import { useI18n } from '../i18n'
import type { Diagnostic, LocalResult, Server } from '../types/contracts'
import { describeProbe } from '../utils/format'
import { Dialog } from './Dialog'

export function DiagnosticsDialog({ mode, server, operationId, diagnostics, close, apply }:
  { mode: 'local' | 'remote'; server: Server; operationId: string | null; diagnostics: Record<string, Diagnostic>;
    close: () => void; apply: (diagnostic: Diagnostic) => void }) {
  const { locale, t } = useI18n()
  const [busy, setBusy] = useState(false)
  const [runId, setRun] = useState<string | null>(null)
  const [local, setLocal] = useState<LocalResult | null>(null)
  const [error, setError] = useState<string | null>(null)
  const run = runId ? diagnostics[runId] : undefined
  const running = Boolean(runId && (!run || run.phase !== 'finished'))
  async function start() {
    setError(null); setBusy(true)
    try {
      if (mode === 'local') { setLocal(null); setLocal(await desktop.localProbe(server.proxy)) }
      else if (operationId) {
        const id = await desktop.diagnose(server.id, operationId)
        setRun(id)
        apply(await desktop.diagnosis(id))
      }
    } catch (err) { setError(describeError(err, t.diagnostics.probeFailedFallback, locale)) }
    finally { setBusy(false) }
  }
  async function cancel() {
    if (!runId) return
    try { await desktop.cancelDiagnosis(runId); apply(await desktop.diagnosis(runId)) }
    catch (err) { setError(describeError(err, t.diagnostics.cancelFailedFallback, locale)) }
  }
  return <Dialog title={mode === 'local' ? t.diagnostics.localTitle : t.diagnostics.remoteTitle} close={close}>
    <p className="muted">{mode === 'local' ? t.diagnostics.localDesc : t.diagnostics.remoteDesc}</p>
    <div aria-live="polite">
      {mode === 'local' && busy && <p>{t.diagnostics.checking}</p>}
      {local && <dl><div><dt>{t.diagnostics.localTcp}</dt><dd>{local.tcpReachable ? t.diagnostics.reachable : t.diagnostics.unreachable}</dd></div><div><dt>HTTPS</dt><dd>{describeProbe(local.https, locale)}</dd></div></dl>}
      {runId && <dl><div><dt>{t.diagnostics.status}</dt><dd>{run ? t.diagnostics.phases[run.phase] : t.diagnostics.preparing}</dd></div>
        {run && <div><dt>{t.diagnostics.target}</dt><dd>{run.target}</dd></div>}{run?.result && <div><dt>{t.diagnostics.result}</dt><dd>{describeProbe(run.result, locale)}</dd></div>}
        {run?.elapsedMs !== null && run?.elapsedMs !== undefined && <div><dt>{t.diagnostics.elapsed}</dt><dd>{run.elapsedMs} ms</dd></div>}</dl>}
    </div>
    {error && <p className="notice error" role="alert">{error}</p>}
    <footer className="dialog-actions"><button className="secondary" onClick={close}>{t.common.close}</button>
      {running ? <button className="secondary" onClick={() => void cancel()}>{t.diagnostics.cancel}</button>
        : <button className="primary" onClick={() => void start()} disabled={busy || (mode === 'remote' && !operationId)}>{t.diagnostics.start}</button>}</footer>
  </Dialog>
}
