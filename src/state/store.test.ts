import { describe, expect, it } from 'vitest'
import type { Diagnostic } from '../types/contracts'
import { initialStore, reduceStore } from './store'

import { bootstrap, idle, server } from './fixtures'

describe('desktop reconciliation', () => {
  it('merges early connection events using the exact decimal sequence', () => {
    const newest = { ...idle, operationId: 'new', attemptId: 2, seq: '9007199254740993', state: 'connected' } as const
    let state = reduceStore(initialStore, { type: 'connection', value: newest })
    state = reduceStore(state, { type: 'bootstrap', value: { ...bootstrap,
      connections: [{ ...idle, operationId: 'old', seq: '9007199254740992' }] } })
    expect(state.connections[server.id]).toEqual(newest)
    expect(reduceStore(state, { type: 'connection', value: { ...idle, seq: '9007199254740992' } })).toBe(state)
  })

  it('rejects a late list after deleting its only server', () => {
    let state = reduceStore(initialStore, { type: 'bootstrap', value: bootstrap })
    state = reduceStore(state, { type: 'bootstrap', value: { ...bootstrap, generation: '4', servers: [], connections: [] } })
    state = reduceStore(state, { type: 'connection', value: { ...idle, seq: '5' } })
    state = reduceStore(state, { type: 'bootstrap', value: bootstrap })
    expect(state.catalog?.servers).toEqual([])
    expect(state.connections).toEqual({})
  })

  it('keeps a finished diagnosis when a queued update arrives late', () => {
    const diagnosis: Diagnostic = { serverId: server.id, operationId: 'new', attemptId: 2, runId: 'd', target: 'example',
      source: 'manual', phase: 'finished', elapsedMs: 5, result: { outcome: 'targetRejected', httpStatus: 403 } }
    let state = reduceStore(initialStore, { type: 'diagnostic', value: diagnosis })
    state = reduceStore(state, { type: 'bootstrap', value: { ...bootstrap, diagnostics: [{ ...diagnosis, phase: 'queued', result: null }] } })
    expect(state.diagnostics.d.result?.httpStatus).toEqual(403)
  })
})
