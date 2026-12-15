import { useState } from 'react'
import { describeError, desktop } from '../api/desktop'
import { useI18n } from '../i18n'
import type { Diagnostic, LocalResult, RemoteEnvInspection, Server, SshdDirectiveState } from '../types/contracts'
import { describeProbe } from '../utils/format'
import { Dialog } from './Dialog'

export function DiagnosticsDialog({ mode, server, operationId, diagnostics, close, apply }:
  { mode: 'local' | 'remote'; server: Server; operationId: string | null; diagnostics: Record<string, Diagnostic>;
    close: () => void; apply: (diagnostic: Diagnostic) => void }) {
  const { locale, t } = useI18n()
  const [busy, setBusy] = useState(false)
  const [fixingPermit, setFixingPermit] = useState(false)
  const [runId, setRun] = useState<string | null>(null)
  const [local, setLocal] = useState<LocalResult | null>(null)
  const [remoteEnv, setRemoteEnv] = useState<RemoteEnvInspection | null>(null)
  const [notice, setNotice] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)
  const run = runId ? diagnostics[runId] : undefined
  const running = Boolean(runId && (!run || run.phase !== 'finished'))
  const sshdLabel = (state: SshdDirectiveState) => state === 'enabled'
    ? t.diagnostics.sshdStateEnabled
    : state === 'disabled' ? t.diagnostics.sshdStateDisabled : t.diagnostics.sshdStateUnknown
  async function start() {
    setError(null); setNotice(null); setBusy(true)
    try {
      if (mode === 'local') { setLocal(null); setLocal(await desktop.localProbe(server.proxy)) }
      else if (operationId) {
        setRemoteEnv(null)
        const [id, envInfo] = await Promise.all([
          desktop.diagnose(server.id, operationId),
          desktop.inspectRemoteEnv(server.id, operationId).catch(() => null),
        ])
        setRun(id)
        setRemoteEnv(envInfo)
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
  async function copySshdFix() {
    setError(null); setNotice(null)
    try {
      const bundle = await desktop.commands(server.id)
      await desktop.copy(bundle.sshdPermitEnvCommand)
      setNotice(t.diagnostics.copiedFixNotice)
    } catch (err) {
      setError(describeError(err, t.proxyCommands.copyFailedError, locale))
    }
  }
  async function enableSshdFix() {
    if (!operationId) return
    setError(null); setNotice(null); setFixingPermit(true)
    try {
      const updated = await desktop.enablePermitUserEnvironment(server.id, operationId)
      setRemoteEnv(updated)
      setNotice(t.diagnostics.enabledSshdFixNotice)
    } catch (err) {
      setError(describeError(err, t.diagnostics.probeFailedFallback, locale))
    } finally {
      setFixingPermit(false)
    }
  }
  const permitNeedsFix = Boolean(
    remoteEnv && (
      remoteEnv.permitUserEnvironment === 'disabled' ||
      (remoteEnv.permitUserEnvironment === 'unknown' && !remoteEnv.effectiveForPort)
    )
  )
  return <Dialog title={mode === 'local' ? t.diagnostics.localTitle : t.diagnostics.remoteTitle} close={close}>
    <p className="muted">{mode === 'local' ? t.diagnostics.localDesc : t.diagnostics.remoteDesc}</p>
    <div aria-live="polite">
      {mode === 'local' && busy && <p>{t.diagnostics.checking}</p>}
      {local && <dl><div><dt>{t.diagnostics.localTcp}</dt><dd>{local.tcpReachable ? t.diagnostics.reachable : t.diagnostics.unreachable}</dd></div><div><dt>HTTPS</dt><dd>{describeProbe(local.https, locale)}</dd></div></dl>}
      {runId && <dl><div><dt>{t.diagnostics.status}</dt><dd>{run ? t.diagnostics.phases[run.phase] : t.diagnostics.preparing}</dd></div>
        {run && <div><dt>{t.diagnostics.target}</dt><dd>{run.target}</dd></div>}{run?.result && <div><dt>{t.diagnostics.result}</dt><dd>{describeProbe(run.result, locale)}</dd></div>}
        {run?.elapsedMs !== null && run?.elapsedMs !== undefined && <div><dt>{t.diagnostics.elapsed}</dt><dd>{run.elapsedMs} ms</dd></div>}</dl>}
      {mode === 'remote' && remoteEnv && <section className="diag-section">
        <h3>{t.diagnostics.remoteEnvSection}</h3>
        <dl>
          <div><dt>{t.diagnostics.envFileLabel}</dt><dd>{remoteEnv.envFileManaged ? t.diagnostics.envFileManaged : remoteEnv.envFileExists ? t.diagnostics.envFilePresent : t.diagnostics.envFileMissing}</dd></div>
          <div><dt>{t.diagnostics.permitUserEnvLabel}</dt><dd>{sshdLabel(remoteEnv.permitUserEnvironment)}</dd></div>
          <div><dt>{t.diagnostics.usePamLabel}</dt><dd>{sshdLabel(remoteEnv.usePam)}</dd></div>
          <div><dt>{t.diagnostics.sessionProxyLabel}</dt><dd className="mono">{remoteEnv.activeProxyEnv ? t.diagnostics.sessionProxyEffective(remoteEnv.activeProxyEnv) : t.diagnostics.sessionProxyMissing}</dd></div>
        </dl>
        {permitNeedsFix && remoteEnv && <div className="notice warning">
          <span>{remoteEnv.permitUserEnvironment === 'disabled' ? t.diagnostics.permitUserEnvWarning : t.diagnostics.permitUserEnvUnknownWarning}</span>
          <div className="remote-env-actions">
            {remoteEnv.canConfigureSshd && operationId && (
              <button type="button" className="primary" onClick={() => void enableSshdFix()} disabled={fixingPermit}>
                {fixingPermit ? t.diagnostics.enablingSshdFix : t.diagnostics.enableSshdFix}
              </button>
            )}
            <button type="button" className="secondary" onClick={() => void copySshdFix()}>{t.diagnostics.copySshdFix}</button>
          </div>
          <small className="muted">{t.diagnostics.reloadIdeHint}</small>
        </div>}
      </section>}
    </div>
    {notice && <p className="notice" role="status">{notice}</p>}
    {error && <p className="notice error" role="alert">{error}</p>}
    <footer className="dialog-actions"><button className="secondary" onClick={close}>{t.common.close}</button>
      {running ? <button className="secondary" onClick={() => void cancel()}>{t.diagnostics.cancel}</button>
        : <button className="primary" onClick={() => void start()} disabled={busy || (mode === 'remote' && !operationId)}>{t.diagnostics.start}</button>}</footer>
  </Dialog>
}
