import { useEffect, useState } from 'react'
import type { ConnectionSnapshot, Server } from '../types/contracts'
import { cleanupText, endpoint, failureText, isActive, outcomeLabel, serverEndpoint, stateLabel, timeLabel } from '../utils/format'

export function ConnectionPanel({ server, snapshot, busy, connect, disconnect, edit, remove, forget, local, diagnose, commands }:
  { server: Server; snapshot?: ConnectionSnapshot; busy: boolean; connect: () => void; disconnect: () => void;
    edit: () => void; remove: () => void; forget: () => void; local: () => void; diagnose: () => void; commands: () => void }) {
  const state = snapshot?.state ?? 'disconnected'
  const active = isActive(snapshot)
  const [now, setNow] = useState(Date.now())
  const liveTimer = Boolean(snapshot?.retryAt || snapshot?.connectedAt)
  useEffect(() => {
    if (!liveTimer) return
    const clock = window.setInterval(() => setNow(Date.now()), 1000)
    return () => window.clearInterval(clock)
  }, [liveTimer])
  const remaining = snapshot?.retryAt && Math.max(0, Math.ceil((Date.parse(snapshot.retryAt) - Math.max(now, Date.now())) / 1000))
  const elapsed = snapshot?.connectedAt && Math.max(0, Math.floor((now - Date.parse(snapshot.connectedAt)) / 1000))
  const health = snapshot?.health === 'healthy' && !snapshot.healthStale ? '代理可用'
    : snapshot?.healthStale ? '代理诊断已过期'
    : snapshot?.health === 'degraded' ? '代理检查异常'
    : snapshot?.health === 'checking' ? '正在检查代理' : '代理未验证'
  const action = state === 'waitingRetry' ? '取消重连' : state === 'connected' ? '断开连接' : active ? '取消连接' : '连接服务器'
  const cleanup = cleanupText(snapshot?.cleanup ?? null)
  return <>
    <header className="server-header">
      <div><h1>{server.name}</h1><p className="mono">{serverEndpoint(server)}</p></div>
      <div className="server-tools"><button className="secondary" onClick={edit}>编辑</button><button className="text-button danger-text" onClick={remove} disabled={busy}>删除</button></div>
    </header>
    <section className="route-card" aria-label="隧道路径">
      <div className="panel-heading"><h2>连接路径</h2><span className="status"><i className={'dot ' + (state === 'connected' ? 'green' : active ? 'amber' : '')} />{stateLabel[state]}</span></div>
      <ol className="route">
        <li><span>远端监听</span><strong>{endpoint('127.0.0.1', server.remotePort)}</strong></li>
        <li><span>SSH 隧道</span><strong>{endpoint(server.host, server.sshPort)}</strong></li>
        <li><span>本机代理 · {server.proxy.protocol.toUpperCase()}</span><strong>{endpoint(server.proxy.loopbackHost, server.proxy.port)}</strong></li>
      </ol>
      <div className="route-action">
        <button className="primary" onClick={active ? disconnect : connect} disabled={busy || state === 'cleaningUp' || state === 'disconnecting'}>{action}</button>
        <button className="secondary" onClick={commands}>代理命令</button>
        <button className="secondary" onClick={diagnose} disabled={state !== 'connected'}>远端诊断</button>
      </div>
      <div aria-live="polite" className="route-note">
        {state === 'connected' && <><strong>{health}</strong>{snapshot?.checkedAt && ' · ' + timeLabel(snapshot.checkedAt)}{snapshot?.checkedTarget && ' · ' + snapshot.checkedTarget}</>}
        {remaining !== null && remaining !== undefined && state === 'waitingRetry' && '预计 ' + remaining + ' 秒后重连'}
        {snapshot?.checkOutcome && snapshot.checkOutcome !== 'success' && state === 'connected' && <p>{outcomeLabel[snapshot.checkOutcome]}</p>}
        {snapshot?.lastError && <p>{failureText(snapshot.lastError)}</p>}
        {cleanup && <p>{cleanup}</p>}
      </div>
    </section>
    <div className="detail-grid">
      <section className="panel"><h2>会话</h2><dl>
        <div><dt>认证方式</dt><dd>{server.authMethod === 'privateKey' ? 'SSH 私钥' : '密码'}</dd></div>
        <div><dt>自动重连</dt><dd>{server.autoReconnect ? '开启' : '关闭'}</dd></div>
        {state === 'connected' && <div><dt>连接时长</dt><dd>{elapsed || 0} 秒</dd></div>}
        <div><dt>已保存凭据</dt><dd>{server.hasSavedCredential ? '有' : '无'}</dd></div>
      </dl>{server.hasSavedCredential && <button className="text-button" onClick={forget} disabled={active || busy}>移除已保存凭据</button>}</section>
      <section className="panel"><h2>本机代理</h2><p className="mono proxy-detail">{endpoint(server.proxy.loopbackHost, server.proxy.port)}</p>
        <p className="muted">检查代理端口和 HTTPS 请求。</p><button className="secondary" onClick={local}>测试本机代理</button>
      </section>
    </div>
  </>
}
