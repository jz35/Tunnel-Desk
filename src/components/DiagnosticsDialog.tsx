import { useState } from 'react'
import { describeError, desktop } from '../api/desktop'
import type { Diagnostic, LocalResult, Server } from '../types/contracts'
import { describeProbe } from '../utils/format'
import { Dialog } from './Dialog'

const phases = { queued: '正在排队', running: '检查中', finished: '检查完成' }

export function DiagnosticsDialog({ mode, server, operationId, diagnostics, close, apply }:
  { mode: 'local' | 'remote'; server: Server; operationId: string | null; diagnostics: Record<string, Diagnostic>;
    close: () => void; apply: (diagnostic: Diagnostic) => void }) {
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
    } catch (err) { setError(describeError(err, '无法完成本次代理检查。')) }
    finally { setBusy(false) }
  }
  async function cancel() {
    if (!runId) return
    try { await desktop.cancelDiagnosis(runId); apply(await desktop.diagnosis(runId)) }
    catch (err) { setError(describeError(err, '取消诊断失败。')) }
  }
  return <Dialog title={mode === 'local' ? '本机代理诊断' : '远端代理诊断'} close={close}>
    <p className="muted">{mode === 'local' ? '分别检查本机端口和 HTTPS 请求。' : '从远端的回环监听端口发起 HTTPS 请求。'}</p>
    <div aria-live="polite">
      {mode === 'local' && busy && <p>检查中…</p>}
      {local && <dl><div><dt>本机 TCP</dt><dd>{local.tcpReachable ? '可达' : '不可达'}</dd></div><div><dt>HTTPS</dt><dd>{describeProbe(local.https)}</dd></div></dl>}
      {runId && <dl><div><dt>诊断状态</dt><dd>{run ? phases[run.phase] : '准备中'}</dd></div>
        {run && <div><dt>目标</dt><dd>{run.target}</dd></div>}{run?.result && <div><dt>结果</dt><dd>{describeProbe(run.result)}</dd></div>}
        {run?.elapsedMs !== null && run?.elapsedMs !== undefined && <div><dt>耗时</dt><dd>{run.elapsedMs} ms</dd></div>}</dl>}
    </div>
    {error && <p className="notice error" role="alert">{error}</p>}
    <footer className="dialog-actions"><button className="secondary" onClick={close}>关闭</button>
      {running ? <button className="secondary" onClick={() => void cancel()}>取消诊断</button>
        : <button className="primary" onClick={() => void start()} disabled={busy || (mode === 'remote' && !operationId)}>开始检查</button>}</footer>
  </Dialog>
}
