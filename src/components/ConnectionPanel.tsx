import { useEffect, useState } from 'react'
import { useI18n } from '../i18n'
import type { TrafficSeries } from '../state/store'
import type { ConnectionSnapshot, Server } from '../types/contracts'
import { cleanupText, endpoint, failureText, formatBytes, formatRate, getOutcomeLabel, getStateLabel, isActive, serverEndpoint, timeLabel } from '../utils/format'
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
  WrenchIcon,
} from './Icons'

function buildSparklinePoints(values: number[], width: number, height: number, maxVal: number): string {
  if (values.length === 0) return ''
  const pad = 2
  const usableW = width - pad * 2
  const usableH = height - pad * 2
  if (values.length === 1) {
    const y = pad + usableH - (values[0] / maxVal) * usableH
    return `${pad},${y.toFixed(1)} ${(width - pad).toFixed(1)},${y.toFixed(1)}`
  }
  return values.map((v, idx) => {
    const x = pad + (idx / (values.length - 1)) * usableW
    const y = pad + usableH - (v / maxVal) * usableH
    return `${x.toFixed(1)},${y.toFixed(1)}`
  }).join(' ')
}

export function ConnectionPanel({ server, snapshot, traffic, busy, connect, disconnect, edit, remove, forget, local, diagnose, commands, openIdeCommands, enablePermitEnv, setupKey, openTools }:
  { server: Server; snapshot?: ConnectionSnapshot; traffic?: TrafficSeries; busy: boolean; connect: () => void; disconnect: () => void;
    edit: () => void; remove: () => void; forget: () => void; local: () => void; diagnose: () => void; commands: () => void;
    openIdeCommands?: () => void; enablePermitEnv?: () => void; setupKey: () => void; openTools?: () => void }) {
  const { locale, t } = useI18n()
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
  const health = snapshot?.health === 'healthy' && !snapshot.healthStale ? t.connection.healthHealthy
    : snapshot?.healthStale ? t.connection.healthStale
    : snapshot?.health === 'degraded' ? t.connection.healthDegraded
    : snapshot?.health === 'checking' ? t.connection.healthChecking : t.connection.healthUnverified
  const action = state === 'waitingRetry' ? t.connection.cancelReconnect
    : connected ? t.connection.disconnect
    : active ? t.connection.cancelConnect : t.connection.connect
  const cleanup = cleanupText(snapshot?.cleanup ?? null, locale)
  const statusTone = connected ? 'connected' : active ? 'pending' : ''
  const dotTone = connected ? 'green' : active ? 'amber' : ''
  const primaryClass = 'primary' + (connected ? ' is-connected' : active ? ' is-pending' : '')
  const remoteEnv = snapshot?.remoteEnvStatus
  const permitNeedsFix = Boolean(
    connected && remoteEnv && (
      remoteEnv.permitUserEnvironment === 'disabled' ||
      (remoteEnv.permitUserEnvironment === 'unknown' && !remoteEnv.effectiveInSession)
    )
  )

  return <>
    <header className="server-header">
      <div className="server-title-group">
        <h1>{server.name}</h1>
        <p className="mono server-endpoint">{serverEndpoint(server)}</p>
      </div>
      <div className="server-tools">
        <button className="secondary" onClick={edit}><EditIcon size={14} />{t.common.edit}</button>
        <button className="secondary danger-text" onClick={remove} disabled={busy}><TrashIcon size={14} />{t.common.delete}</button>
      </div>
    </header>

    <section className={'route-card' + (statusTone ? ' state-' + statusTone : '')} aria-label={t.connection.routeAria}>
      <div className="panel-heading">
        <h2 className="panel-title"><ActivityIcon size={15} />{t.connection.routeTitle}</h2>
        <span className={'status-pill' + (statusTone ? ' ' + statusTone : '')}>
          <i className={'dot ' + dotTone} />
          {getStateLabel(state, locale)}
        </span>
      </div>

      <ol className="route">
        <li className="route-node">
          <div className="route-node-head">
            <span className="route-node-label"><ServerIcon size={13} />{t.connection.remoteListen}</span>
            <span className="proto-badge">REMOTE</span>
          </div>
          <strong>{endpoint('127.0.0.1', server.remotePort)}</strong>
        </li>
        <li className="route-connector" aria-hidden="true"><ArrowLeftIcon size={16} /></li>
        <li className="route-node">
          <div className="route-node-head">
            <span className="route-node-label"><ShieldIcon size={13} />{t.connection.sshTunnel}</span>
            <span className="proto-badge">SSH</span>
          </div>
          <strong>{endpoint(server.host, server.sshPort)}</strong>
          {server.jumpHost && (
            <small className="mono route-sub">
              {t.connection.viaJump(`${server.jumpHost.username}@${endpoint(server.jumpHost.host, server.jumpHost.sshPort)}`)}
            </small>
          )}
        </li>
        <li className="route-connector" aria-hidden="true"><ArrowLeftIcon size={16} /></li>
        <li className="route-node">
          <div className="route-node-head">
            <span className="route-node-label"><LaptopIcon size={13} />{t.connection.localProxy}</span>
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
          {t.connection.proxyCommands}
        </button>
        <button className="secondary" onClick={diagnose} disabled={!connected}>
          <PulseCheckIcon size={15} />
          {t.connection.remoteDiagnostics}
        </button>
        {openTools && (
          <button className="secondary" onClick={openTools} disabled={!connected}>
            <WrenchIcon size={15} />
            {t.connection.remoteTools}
          </button>
        )}
      </div>

      <div aria-live="polite" className="route-note">
        {connected && <><strong>{health}</strong>{snapshot?.checkedAt && ' · ' + timeLabel(snapshot.checkedAt, locale)}{snapshot?.checkedTarget && ' · ' + snapshot.checkedTarget}</>}
        {typeof remaining === 'number' && state === 'waitingRetry' && t.connection.retryInSeconds(remaining)}
        {snapshot?.checkOutcome && snapshot.checkOutcome !== 'success' && connected && <p>{getOutcomeLabel(snapshot.checkOutcome, locale)}</p>}
        {connected && remoteEnv && !permitNeedsFix && <p>
          {remoteEnv.effectiveInSession
            ? t.connection.remoteEnvEffective
            : remoteEnv.synced ? t.connection.remoteEnvSynced : t.connection.remoteEnvSyncFailed}
        </p>}
        {connected && snapshot?.keySetupStatus && <p className="mono">
          {t.connection.keySetupReady(snapshot.keySetupStatus.sshConfigAlias)}
          {snapshot.keySetupStatus.remoteForwardConflict && ` · ${t.connection.keySetupConflictWarning}`}
        </p>}
        {snapshot?.lastError && <p>{failureText(snapshot.lastError, locale)}</p>}
        {cleanup && <p>{cleanup}</p>}
      </div>

      {permitNeedsFix && remoteEnv && (
        <div className="notice warning remote-env-banner" role="alert">
          <span>
            {remoteEnv.permitUserEnvironment === 'disabled'
              ? t.connection.remoteEnvPermitWarning
              : t.connection.remoteEnvUnknownWarning}
          </span>
          <div className="remote-env-actions">
            {remoteEnv.canConfigureSshd && enablePermitEnv && (
              <button type="button" className="primary" onClick={enablePermitEnv} disabled={busy}>
                {t.connection.remoteEnvEnableFix}
              </button>
            )}
            <button type="button" className="secondary" onClick={openIdeCommands ?? commands}>
              {t.connection.remoteEnvViewFix}
            </button>
          </div>
        </div>
      )}
    </section>

    <div className="detail-grid">
      <section className="panel">
        <div className="panel-heading">
          <h2 className="panel-title"><KeyIcon size={15} />{t.connection.sessionTitle}</h2>
        </div>
        <dl>
          <div><dt>{t.connection.authMethod}</dt><dd>{server.authMethod === 'privateKey' ? t.connection.authPrivateKey : server.authMethod === 'agent' ? t.connection.authAgent : t.connection.authPassword}</dd></div>
          {server.jumpHost && <div><dt>{t.connection.jumpHost}</dt><dd className="mono">{server.jumpHost.username}@{endpoint(server.jumpHost.host, server.jumpHost.sshPort)}</dd></div>}
          <div><dt>{t.connection.autoReconnect}</dt><dd>{server.autoReconnect ? t.common.on : t.common.off}</dd></div>
          <div><dt>{t.connection.syncRemoteEnv}</dt><dd>{server.syncRemoteEnv ? t.common.on : t.common.off}</dd></div>
          {connected && <div><dt>{t.connection.duration}</dt><dd className="mono">{t.connection.durationSeconds(elapsed || 0)}</dd></div>}
          <div><dt>{t.connection.savedCredential}</dt><dd>{server.hasSavedCredential ? t.common.yes : t.common.no}</dd></div>
        </dl>
        <div className="session-actions">
          {connected && (
            <button className="secondary session-setup-key" onClick={setupKey} disabled={busy}>
              <KeyIcon size={14} />
              {t.connection.setupSshKey}
            </button>
          )}
          {server.hasSavedCredential && (
            <button className="text-button session-forget" onClick={forget} disabled={active || busy}>{t.connection.forgetCredential}</button>
          )}
        </div>
      </section>

      <section className="panel">
        <div className="panel-heading">
          <h2 className="panel-title"><LaptopIcon size={15} />{t.connection.localProxy}</h2>
          <span className="proto-badge">{server.proxy.protocol.toUpperCase()}</span>
        </div>
        <div className="proxy-card-body">
          <div>
            <div className="proxy-address-row">
              <p className="mono proxy-detail">{endpoint(server.proxy.loopbackHost, server.proxy.port)}</p>
            </div>
            <p className="muted proxy-hint">{t.connection.localProxyHint}</p>
          </div>
          <button className="secondary" onClick={local}>
            <PulseCheckIcon size={15} />
            {t.connection.testLocalProxy}
          </button>
        </div>
      </section>
    </div>

    {connected && (() => {
      const latest = traffic?.latest
      const history = traffic?.history ?? []
      const maxRate = Math.max(1024, ...history.flatMap(item => [item.down, item.up]))
      const downPoints = buildSparklinePoints(history.map(item => item.down), 180, 40, maxRate)
      const upPoints = buildSparklinePoints(history.map(item => item.up), 180, 40, maxRate)
      return (
        <section className="panel traffic-panel">
          <div className="panel-heading">
            <h2 className="panel-title"><ActivityIcon size={15} />{t.connection.trafficTitle}</h2>
            <span className="proto-badge mono">{t.connection.activeChannels}: {latest?.activeChannels ?? 0}</span>
          </div>
          <div className="traffic-body">
            <div className="traffic-stats">
              <div className="traffic-stat">
                <span>{t.connection.downloadRate}</span>
                <strong className="mono traffic-down">{formatRate(latest?.rateDownBps ?? 0)}</strong>
              </div>
              <div className="traffic-stat">
                <span>{t.connection.uploadRate}</span>
                <strong className="mono traffic-up">{formatRate(latest?.rateUpBps ?? 0)}</strong>
              </div>
              <div className="traffic-stat">
                <span>{t.connection.totalTraffic}</span>
                <strong className="mono">↓ {formatBytes(latest?.bytesDown ?? '0')} · ↑ {formatBytes(latest?.bytesUp ?? '0')}</strong>
              </div>
            </div>
            <svg className="traffic-sparkline" viewBox="0 0 180 40" role="img" aria-label={t.connection.trafficSparklineAria}>
              <line x1="2" y1="38" x2="178" y2="38" className="sparkline-baseline" />
              {upPoints && <polyline fill="none" className="sparkline-up" points={upPoints} />}
              {downPoints && <polyline fill="none" className="sparkline-down" points={downPoints} />}
            </svg>
          </div>
        </section>
      )
    })()}
  </>
}
