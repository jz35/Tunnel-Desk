import { useCallback, useEffect, useReducer, useState } from 'react'
import type { UnlistenFn } from '@tauri-apps/api/event'
import { describeError, desktop } from '../api/desktop'
import { useI18n } from '../i18n'
import type { ConnectionSnapshot, Diagnostic, TrafficMetrics } from '../types/contracts'
import { initialStore, reduceStore } from './store'

type StartupErrorState =
  | { kind: 'notDesktop' }
  | { kind: 'subscribeFailed' }
  | { kind: 'loadFailed'; error: unknown }
  | null

export function useDesktopEvents() {
  const { locale, t } = useI18n()
  const [store, dispatch] = useReducer(reduceStore, initialStore)
  const [startupErrorState, setStartupErrorState] = useState<StartupErrorState>(null)
  const [shutdown, setShutdown] = useState<'running' | 'closing' | 'failed'>('running')
  const [generation, restart] = useReducer((value: number) => value + 1, 0)
  const refresh = useCallback(async () => {
    const value = await desktop.bootstrap()
    if (value.schemaVersion !== 1) throw new Error('Unsupported desktop event schema')
    dispatch({ type: 'bootstrap', value })
  }, [])

  useEffect(() => {
    if (!desktop.available()) {
      setStartupErrorState({ kind: 'notDesktop' })
      return
    }
    let disposed = false
    let ready = false
    let inFlight = false
    let requested = false
    const listeners: UnlistenFn[] = []
    const synchronize = async () => {
      requested = true
      if (!ready || inFlight || disposed) return
      inFlight = true
      try {
        while (requested && !disposed) {
          requested = false
          const value = await desktop.bootstrap()
          if (value.schemaVersion !== 1) throw new Error('Unsupported desktop event schema')
          if (!disposed) {
            dispatch({ type: 'bootstrap', value })
            setStartupErrorState(null)
          }
        }
      } catch (error) {
        if (!disposed) setStartupErrorState({ kind: 'loadFailed', error })
      } finally {
        inFlight = false
      }
    }
    const retain = async (listener: Promise<UnlistenFn>) => {
      const unlisten = await listener
      if (disposed) unlisten()
      else listeners.push(unlisten)
    }
    void Promise.all([
      retain(desktop.listen<ConnectionSnapshot>('connection_changed', event => {
        if (!disposed) dispatch({ type: 'connection', value: event.payload })
      })),
      retain(desktop.listen<Diagnostic>('diagnostic_updated', event => {
        if (!disposed) dispatch({ type: 'diagnostic', value: event.payload })
      })),
      retain(desktop.listen<TrafficMetrics>('traffic_updated', event => {
        if (!disposed) dispatch({ type: 'traffic', value: event.payload })
      })),
      retain(desktop.listen('servers_changed', () => void synchronize())),
      retain(desktop.listen('sync_required', () => void synchronize())),
      retain(desktop.listen('shutdown_started', () => setShutdown('closing'))),
      retain(desktop.listen('shutdown_failed', () => setShutdown('failed'))),
    ]).then(() => { ready = true; return synchronize() }).catch(() => {
      if (!disposed) setStartupErrorState({ kind: 'subscribeFailed' })
    })
    return () => {
      disposed = true
      listeners.forEach(unlisten => unlisten())
    }
  }, [generation])

  const startupError = !startupErrorState ? null
    : startupErrorState.kind === 'notDesktop' ? t.boot.openInDesktop
    : startupErrorState.kind === 'subscribeFailed' ? t.boot.subscribeFailed
    : describeError(startupErrorState.error, t.boot.loadFailed, locale)

  return { store, dispatch, startupError, shutdown, refresh, restart }
}
