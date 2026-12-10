import { useEffect, useState } from 'react'
import type { ConnectionSnapshot, Server } from '../types/contracts'
import { cleanupText, endpoint, failureText, isActive, outcomeLabel, serverEndpoint, stateLabel, timeLabel } from '../utils/format'
import {
  ActivityIcon,
  ArrowLeftIcon,
  EditIcon,
  KeyIcon,
  LaptopIcon,
  PowerIcon,
  PulseCheckIcon,
  ServerIcon,
  ShieldIcon,
  TerminalIcon,
  TrashIcon,
} from './Icons'

export function ConnectionPanel({ server, snapshot, busy, connect, disconnect, edit, remove, forget, local, diagnose, commands }:
  { server: Server; snapshot?: ConnectionSnapshot; busy: boolean; connect: () => void; disconnect: () => void;
    edit: () => void; remove: () => void; forget: () => void; local: () => void; diagnose: () => void; commands: () => void }) {
  const state = snapshot?.state ?? 'disconnected'
  const active = isActive(snapshot)
  const connected = state === 'connected'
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
  const action = state === 'waitingRetry' ? '取消重连' : connected ? '断开连接' : active ? '取消连接' : '连接服务器'
  const cleanup = cleanupText(snapshot?.cleanup ?? null)
  const statusTone = connected ? 'connected' : active ? 'pending' : ''
  const dotTone = connected ? 'green' : active ? 'amber' : ''
  const primaryClass = 'primary' + (connected ? ' is-connected' : active ? ' is-pending' : '')

  return <>
    <header className="server-header">
      <div className="server-title-group">
        <h1>{server.name}</h1>
        <p className="mono server-endpoint">{serverEndpoint(server)}</p>
      </div>
      <div className="server-tools">
        <button className="secondary" onClick={edit}><EditIcon size={14} />编辑</button>
        <button className="secondary danger-text" onClick={remove} disabled={busy}><TrashIcon size={14} />删除</button>
      </div>
    </header>

    <section className={'route-card' + (statusTone ? ' state-' + statusTone : '')} aria-label="隧道路径">
      <div className="panel-heading">
        <h2 className="panel-title"><ActivityIcon size={15} />连接路径</h2>
        <span className={'status-pill' + (statusTone ? ' ' + statusTone : '')}>
          <i className={'dot ' + dotTone} />
          {stateLabel[state]}
        </span>
      </div>

      <ol className="route">
        <li className="route-node">
          <div className="route-node-head">
            <span className="route-node-label"><ServerIcon size={13} />远端监听</span>
            <span className="proto-badge">REMOTE</span>
          </div>
          <strong>{endpoint('127.0.0.1', server.remotePort)}</strong>
        </li>
        <li className="route-connector" aria-hidden="true"><ArrowLeftIcon size={16} /></li>
        <li className="route-node">
          <div className="route-node-head">
            <span className="route-node-label"><ShieldIcon size={13} />SSH 隧道</span>
            <span className="proto-badge">SSH</span>
          </div>
          <strong>{endpoint(server.host, server.sshPort)}</strong>
        </li>
        <li className="route-connector" aria-hidden="true"><ArrowLeftIcon size={16} /></li>
        <li className="route-node">
          <div className="route-node-head">
            <span className="route-node-label"><LaptopIcon size={13} />本机代理</span>
            <span className="proto-badge">{server.proxy.protocol.toUpperCase()}</span>
          </div>
          <strong>{endpoint(server.proxy.loopbackHost, server.proxy.port)}</strong>
        </li>
      </ol>

      <div className="route-action">
        <button className={primaryClass} onClick={active ? disconnect : connect} disabled={busy || state === 'cleaningUp' || state === 'disconnecting'}>
          <PowerIcon size={15} />
          {action}
        </button>
        <button className="secondary" onClick={commands}>
          <TerminalIcon size={15} />
          代理命令
        </button>
        <button className="secondary" onClick={diagnose} disabled={!connected}>
          <PulseCheckIcon size={15} />
          远端诊断
        </button>
      </div>

      <div aria-live="polite" className="route-note">
        {connected && <><strong>{health}</strong>{snapshot?.checkedAt && ' · ' + timeLabel(snapshot.checkedAt)}{snapshot?.checkedTarget && ' · ' + snapshot.checkedTarget}</>}
        {remaining !== null && remaining !== undefined && state === 'waitingRetry' && '预计 ' + remaining + ' 秒后重连'}
        {snapshot?.checkOutcome && snapshot.checkOutcome !== 'success' && connected && <p>{outcomeLabel[snapshot.checkOutcome]}</p>}
        {snapshot?.lastError && <p>{failureText(snapshot.lastError)}</p>}
        {cleanup && <p>{cleanup}</p>}
      </div>
    </section>

    <div className="detail-grid">
      <section className="panel">
        <div className="panel-heading">
          <h2 className="panel-title"><KeyIcon size={15} />会话</h2>
        </div>
        <dl>
          <div><dt>认证方式</dt><dd>{server.authMethod === 'privateKey' ? 'SSH 私钥' : '密码'}</dd></div>
          <div><dt>自动重连</dt><dd>{server.autoReconnect ? '开启' : '关闭'}</dd></div>
          {connected && <div><dt>连接时长</dt><dd className="mono">{elapsed || 0} 秒</dd></div>}
          <div><dt>已保存凭据</dt><dd>{server.hasSavedCredential ? '有' : '无'}</dd></div>
        </dl>
        {server.hasSavedCredential && (
          <button className="text-button session-forget" onClick={forget} disabled={active || busy}>移除已保存凭据</button>
        )}
      </section>

      <section className="panel">
        <div className="panel-heading">
          <h2 className="panel-title"><LaptopIcon size={15} />本机代理</h2>
          <span className="proto-badge">{server.proxy.protocol.toUpperCase()}</span>
        </div>
        <div className="proxy-card-body">
          <div>
            <div className="proxy-address-row">
              <p className="mono proxy-detail">{endpoint(server.proxy.loopbackHost, server.proxy.port)}</p>
            </div>
            <p className="muted proxy-hint">检查本机代理端口连通性与 HTTPS 请求转发。</p>
          </div>
          <button className="secondary" onClick={local}>
            <PulseCheckIcon size={15} />
            测试本机代理
          </button>
        </div>
      </section>
    </div>
  </>
}
