import type { Bootstrap, Catalog, ConnectionSnapshot, Diagnostic, TrafficMetrics } from '../types/contracts'

export type Activity = { seq: string; serverId: string; at: number; snapshot: ConnectionSnapshot }
export type TrafficSeries = { latest: TrafficMetrics; history: { up: number; down: number }[] }
export type Store = {
  catalog: Bootstrap | null
  connections: Record<string, ConnectionSnapshot>
  diagnostics: Record<string, Diagnostic>
  traffic: Record<string, TrafficSeries>
  pendingConnections: Record<string, ConnectionSnapshot>
  pendingDiagnostics: Record<string, Diagnostic>
  activity: Activity[]
}
export const initialStore: Store = {
  catalog: null,
  connections: {},
  diagnostics: {},
  traffic: {},
  pendingConnections: {},
  pendingDiagnostics: {},
  activity: [],
}
type Action = { type: 'bootstrap'; value: Bootstrap } | { type: 'catalog'; value: Catalog }
  | { type: 'connection'; value: ConnectionSnapshot } | { type: 'diagnostic'; value: Diagnostic }
  | { type: 'traffic'; value: TrafficMetrics }
  | { type: 'clearActivity' }
const phase = { queued: 0, running: 1, finished: 2 }
const capped = <T,>(record: Record<string, T>, size: number) => Object.fromEntries(Object.entries(record).slice(-size))
function mergeConnection(map: Store['connections'], value: ConnectionSnapshot) {
  const previous = map[value.serverId]
  return !previous || BigInt(value.seq) > BigInt(previous.seq) ? { ...map, [value.serverId]: value } : map
}
function mergeDiagnostic(map: Store['diagnostics'], value: Diagnostic) {
  const previous = map[value.runId]
  return !previous || phase[value.phase] > phase[previous.phase] ? { ...map, [value.runId]: value } : map
}

export function reduceStore(state: Store, action: Action): Store {
  switch (action.type) {
    case 'bootstrap':
    case 'catalog': {
      const update = action.value
      if (state.catalog && BigInt(update.generation) < BigInt(state.catalog.generation)) return state
      let catalog = action.type === 'bootstrap' ? action.value : state.catalog && { ...state.catalog, ...update }
      if (!catalog) return state
      if (state.catalog && state.catalog.settings.revision > catalog.settings.revision) {
        catalog = { ...catalog, settings: state.catalog.settings }
      }
      const ids = new Set(catalog.servers.map(server => server.id))
      const connections = [...update.connections, ...Object.values(state.connections), ...Object.values(state.pendingConnections)]
        .filter(value => ids.has(value.serverId)).reduce(mergeConnection, {})
      const diagnostics = [...update.diagnostics, ...Object.values(state.diagnostics), ...Object.values(state.pendingDiagnostics)]
        .filter(value => ids.has(value.serverId)).reduce(mergeDiagnostic, {})
      const traffic = Object.fromEntries(
        Object.entries(state.traffic).filter(([id]) => ids.has(id) && connections[id]?.state === 'connected'),
      )
      return { ...state, catalog, connections, diagnostics: capped(diagnostics, 128), traffic,
        pendingConnections: {}, pendingDiagnostics: {},
        activity: state.activity.filter(entry => ids.has(entry.serverId)) }
    }
    case 'connection': {
      const value = action.value
      if (!state.catalog?.servers.some(server => server.id === value.serverId)) {
        return { ...state, pendingConnections: capped(mergeConnection(state.pendingConnections, value), 64) }
      }
      const connections = mergeConnection(state.connections, value)
      if (connections === state.connections) return state
      const before = state.connections[value.serverId]
      const meaningful = before?.state !== value.state || before?.lastError !== value.lastError
      let traffic = state.traffic
      if ((value.state === 'disconnected' || value.state === 'failed') && value.serverId in state.traffic) {
        const nextTraffic = { ...state.traffic }
        delete nextTraffic[value.serverId]
        traffic = nextTraffic
      }
      return { ...state, connections, traffic, activity: meaningful
        ? [{ seq: value.seq, serverId: value.serverId, at: Date.now(), snapshot: value }, ...state.activity].slice(0, 100)
        : state.activity }
    }
    case 'diagnostic': {
      const value = action.value
      if (!state.catalog?.servers.some(server => server.id === value.serverId)) {
        return { ...state, pendingDiagnostics: capped(mergeDiagnostic(state.pendingDiagnostics, value), 64) }
      }
      return { ...state, diagnostics: capped(mergeDiagnostic(state.diagnostics, value), 128) }
    }
    case 'traffic': {
      const value = action.value
      if (!state.catalog?.servers.some(server => server.id === value.serverId)) return state
      const connection = state.connections[value.serverId]
      if (connection && (connection.state !== 'connected' || connection.operationId !== value.operationId)) return state
      const previous = state.traffic[value.serverId]
      const baseHistory = previous && previous.latest.operationId === value.operationId ? previous.history : []
      const history = [...baseHistory, { up: value.rateUpBps, down: value.rateDownBps }].slice(-30)
      return { ...state, traffic: { ...state.traffic, [value.serverId]: { latest: value, history } } }
    }
    case 'clearActivity': return { ...state, activity: [] }
  }
}
