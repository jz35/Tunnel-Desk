import { useCallback, useEffect, useRef, useState } from 'react'
import type { UnlistenFn } from '@tauri-apps/api/event'
import { describeError, desktop } from '../api/desktop'
import { useI18n } from '../i18n'
import type {
  RemoteToolsInspection,
  Server,
  ToolCategory,
  ToolId,
  ToolInstallSnapshot,
  ToolStatus,
} from '../types/contracts'
import { Dialog } from './Dialog'

const CATEGORY_ORDER: ToolCategory[] = ['essentials', 'ai', 'ml']

type Props = {
  server: Server
  operationId: string | null
  close: () => void
}

export function RemoteToolsDialog({ server, operationId, close }: Props) {
  const { locale, t } = useI18n()
  const [inspection, setInspection] = useState<RemoteToolsInspection | null>(null)
  const [loading, setLoading] = useState(false)
  const [selected, setSelected] = useState<Set<ToolId>>(new Set())
  const [runId, setRunId] = useState<string | null>(null)
  const [run, setRun] = useState<ToolInstallSnapshot | null>(null)
  const [notice, setNotice] = useState<{ text: string; error?: boolean } | null>(null)
  const [error, setError] = useState<string | null>(null)
  const logRef = useRef<HTMLPreElement>(null)
  const refreshedRunRef = useRef<string | null>(null)

  const installing = Boolean(runId && (!run || run.phase === 'queued' || run.phase === 'running'))

  const scan = useCallback(async () => {
    if (!operationId) return
    setLoading(true)
    setError(null)
    try {
      const result = await desktop.inspectRemoteTools(server.id, operationId)
      setInspection(result)
      setSelected(prev => {
        const next = new Set<ToolId>()
        for (const id of prev) {
          const tool = result.tools.find(item => item.id === id)
          if (tool && tool.canInstall && !tool.installed) next.add(id)
        }
        return next
      })
    } catch (err) {
      setError(describeError(err, t.remoteTools.inspectFailed, locale))
    } finally {
      setLoading(false)
    }
  }, [locale, operationId, server.id, t.remoteTools.inspectFailed])

  useEffect(() => {
    void scan()
  }, [scan])

  useEffect(() => {
    if (!runId) return
    let active = true
    let unlisten: UnlistenFn | null = null
    void desktop.listen<ToolInstallSnapshot>('tool_install_updated', event => {
      if (!active) return
      if (event.payload.runId === runId) {
        setRun(event.payload)
      }
    }).then(fn => {
      if (active) unlisten = fn
      else fn()
    }).catch(() => {})
    return () => {
      active = false
      if (unlisten) unlisten()
    }
  }, [runId])

  useEffect(() => {
    if (logRef.current) {
      logRef.current.scrollTop = logRef.current.scrollHeight
    }
  }, [run?.logs.length])

  useEffect(() => {
    if (!run || refreshedRunRef.current === run.runId) return
    if (run.phase === 'finished' || run.phase === 'cancelled') {
      refreshedRunRef.current = run.runId
      if (run.phase === 'cancelled') {
        setNotice({ text: t.remoteTools.cancelledNotice })
      } else if (run.error) {
        setNotice({ text: t.remoteTools.failedNotice(run.error), error: true })
      } else {
        setNotice({ text: t.remoteTools.completedNotice })
      }
      void scan()
    }
  }, [run, scan, t.remoteTools])

  function blockedLabel(reason: string | null): string | null {
    if (reason === 'needsPrivilege') return t.remoteTools.needsPrivilegeHint
    if (reason === 'noPackageManager') return t.remoteTools.noPackageManagerHint
    if (reason === 'unsupportedPlatform') return t.remoteTools.unsupportedPlatformHint
    return null
  }

  function toggleTool(tool: ToolStatus) {
    if (!tool.canInstall || tool.installed || installing) return
    setSelected(prev => {
      const next = new Set(prev)
      if (next.has(tool.id)) {
        next.delete(tool.id)
      } else {
        next.add(tool.id)
        for (const dep of tool.requires) {
          const depTool = inspection?.tools.find(item => item.id === dep)
          if (depTool && !depTool.installed && depTool.canInstall) {
            next.add(dep)
          }
        }
      }
      return next
    })
  }

  async function startInstall() {
    if (!operationId || selected.size === 0 || installing) return
    setError(null)
    setNotice(null)
    try {
      const id = await desktop.startToolInstall(server.id, operationId, Array.from(selected))
      setRunId(id)
      refreshedRunRef.current = null
      const snap = await desktop.toolInstallSnapshot(id)
      setRun(snap)
    } catch (err) {
      setError(describeError(err, undefined, locale))
    }
  }

  async function cancelInstall() {
    if (!runId) return
    try {
      await desktop.cancelToolInstall(runId)
    } catch (err) {
      setError(describeError(err, undefined, locale))
    }
  }

  const privilegeLabel = inspection
    ? inspection.system.isRoot
      ? t.remoteTools.rootLabel
      : inspection.system.hasPasswordlessSudo
        ? t.remoteTools.sudoLabel
        : t.remoteTools.nonRootLabel
    : ''

  return (
    <Dialog title={t.remoteTools.title} close={close} busy={installing}>
      <div className="tools-dialog">
        <p className="muted">{t.remoteTools.description}</p>

        <div className="tools-env-bar">
          {inspection ? (
            <div className="tools-env-pills">
              <span className="tool-badge">{inspection.system.os}/{inspection.system.arch}</span>
              <span className="tool-badge">{inspection.system.packageManager}</span>
              <span className="tool-badge">{privilegeLabel}</span>
              <span className="tool-badge">{t.remoteTools.proxyLabel(inspection.proxyUrl)}</span>
            </div>
          ) : (
            <span className="muted">{loading ? t.remoteTools.inspecting : '—'}</span>
          )}
          <button
            type="button"
            className="secondary"
            onClick={() => void scan()}
            disabled={loading || installing || !operationId}
          >
            {t.remoteTools.rescan}
          </button>
        </div>

        {loading && !inspection && <p className="muted" role="status">{t.remoteTools.inspecting}</p>}

        {inspection && CATEGORY_ORDER.map(category => {
          const groupTools = inspection.tools.filter(item => item.category === category)
          if (groupTools.length === 0) return null
          return (
            <section className="tools-group" key={category}>
              <h3 className="tools-group-title">{t.remoteTools.categories[category]}</h3>
              <ul className="tools-list">
                {groupTools.map(tool => {
                  const meta = t.remoteTools.tools[tool.id]
                  const isChecked = selected.has(tool.id)
                  const disabled = tool.installed || !tool.canInstall || installing
                  const reason = !tool.installed ? blockedLabel(tool.blockedReason) : null
                  return (
                    <li
                      key={tool.id}
                      className={'tool-card' + (isChecked ? ' is-selected' : '') + (disabled && !tool.installed ? ' is-disabled' : '')}
                    >
                      <label className="tool-row">
                        <input
                          type="checkbox"
                          checked={isChecked}
                          disabled={disabled}
                          onChange={() => toggleTool(tool)}
                          aria-label={meta.name}
                        />
                        <div className="tool-meta">
                          <div className="tool-title-row">
                            <strong>{meta.name}</strong>
                            {tool.installed ? (
                              <span className="tool-badge ok">{t.remoteTools.installedBadge}</span>
                            ) : (
                              <span className="tool-badge">{t.remoteTools.notInstalledBadge}</span>
                            )}
                            {tool.requires.map(dep => (
                              <span key={dep} className="tool-badge">
                                {t.remoteTools.requiresHint(t.remoteTools.tools[dep].name)}
                              </span>
                            ))}
                          </div>
                          <span className="tool-desc">{meta.description}</span>
                          {tool.installed && tool.version && (
                            <span className="mono tool-version">{tool.version}</span>
                          )}
                          {reason && <span className="tool-hint">{reason}</span>}
                        </div>
                      </label>
                      {!tool.installed && tool.canInstall && (
                        <details className="tool-preview">
                          <summary>{t.remoteTools.previewSummary}</summary>
                          <pre>{tool.previewCommand}</pre>
                        </details>
                      )}
                    </li>
                  )
                })}
              </ul>
            </section>
          )
        })}

        {inspection && <p className="field-hint">{t.remoteTools.autoDepHint}</p>}

        {run && (
          <section className="tools-progress" aria-live="polite">
            <div className="panel-heading">
              <h3>{t.remoteTools.progressTitle}</h3>
            </div>
            <div className="tools-steps">
              {run.steps.map(step => {
                const tone = step.state === 'succeeded' ? 'ok'
                  : step.state === 'failed' ? 'err'
                  : step.state === 'running' ? 'warn'
                  : ''
                return (
                  <span key={step.id} className={'tool-badge' + (tone ? ' ' + tone : '')}>
                    {t.remoteTools.tools[step.id].name} · {t.remoteTools.stepStates[step.state]}
                  </span>
                )
              })}
            </div>
            {run.logs.length > 0 && (
              <>
                <span className="tools-group-title">{t.remoteTools.logsTitle}</span>
                <pre ref={logRef} className="tool-log">{run.logs.join('\n')}</pre>
              </>
            )}
          </section>
        )}

        {notice && (
          <p className={'notice' + (notice.error ? ' error' : '')} role={notice.error ? 'alert' : 'status'}>
            {notice.text}
          </p>
        )}
        {error && <p className="notice error" role="alert">{error}</p>}

        <footer className="dialog-actions">
          <button type="button" className="secondary" onClick={close} disabled={installing}>
            {t.common.close}
          </button>
          {installing ? (
            <button type="button" className="secondary danger-text" onClick={() => void cancelInstall()}>
              {t.remoteTools.cancelInstall}
            </button>
          ) : (
            <button
              type="button"
              className="primary"
              disabled={!operationId || selected.size === 0 || loading}
              onClick={() => void startInstall()}
            >
              {t.remoteTools.installSelected(selected.size)}
            </button>
          )}
        </footer>
      </div>
    </Dialog>
  )
}
