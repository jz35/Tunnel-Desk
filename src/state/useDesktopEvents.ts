import { useCallback, useEffect, useReducer, useState } from 'react'
import type { UnlistenFn } from '@tauri-apps/api/event'
import { describeError, desktop } from '../api/desktop'
import type { ConnectionSnapshot, Diagnostic } from '../types/contracts'
import { initialStore, reduceStore } from './store'

export function useDesktopEvents() {
  const [store, dispatch] = useReducer(reduceStore, initialStore)
  const [startupError, setStartupError] = useState<string | null>(null)
  const [shutdown, setShutdown] = useState<'running' | 'closing' | 'failed'>('running')
  const [generation, restart] = useReducer((value: number) => value + 1, 0)
  const refresh = useCallback(async () => {
    const value = await desktop.bootstrap()
    if (value.schemaVersion !== 1) throw new Error('Unsupported desktop event schema')
    dispatch({ type: 'bootstrap', value })
  }, [])

  useEffect(() => {
    if (!desktop.available()) {
      setStartupError('请在 TunnelDesk 桌面窗口中打开。开发时运行 npm run tauri:dev。')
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
            setStartupError(null)
          }
        }
      } catch (error) {
        if (!disposed) setStartupError(describeError(error, '无法加载桌面数据，请重试。'))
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
      retain(desktop.listen('servers_changed', () => void synchronize())),
      retain(desktop.listen('sync_required', () => void synchronize())),
      retain(desktop.listen('shutdown_started', () => setShutdown('closing'))),
      retain(desktop.listen('shutdown_failed', () => setShutdown('failed'))),
    ]).then(() => { ready = true; return synchronize() }).catch(() => {
      if (!disposed) setStartupError('无法订阅桌面事件，请重试。')
    })
    return () => {
      disposed = true
      listeners.forEach(unlisten => unlisten())
    }
  }, [generation])

  return { store, dispatch, startupError, shutdown, refresh, restart }
}
