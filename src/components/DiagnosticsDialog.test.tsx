import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeAll, expect, it, vi } from 'vitest'
import { desktop } from '../api/desktop'
import { server } from '../state/fixtures'
import type { Diagnostic } from '../types/contracts'
import { DiagnosticsDialog } from './DiagnosticsDialog'

beforeAll(() => {
  Object.defineProperty(HTMLDialogElement.prototype, 'showModal', { configurable: true, value(this: HTMLDialogElement) { this.open = true } })
  Object.defineProperty(HTMLDialogElement.prototype, 'close', { configurable: true, value(this: HTMLDialogElement) { this.open = false } })
})
afterEach(() => { cleanup(); vi.restoreAllMocks() })

it('uses a diagnostic run id to cancel without invoking disconnect, and shows HTTP 403 as a rejection', async () => {
  const run: Diagnostic = { runId: 'run', serverId: server.id, operationId: 'op', attemptId: 1, source: 'manual',
    phase: 'running', elapsedMs: null, target: 'https://example.com', result: null }
  vi.spyOn(desktop, 'diagnose').mockResolvedValue(run.runId)
  vi.spyOn(desktop, 'diagnosis').mockResolvedValue(run)
  vi.spyOn(desktop, 'inspectRemoteEnv').mockResolvedValue({
    envFileExists: true,
    envFileManaged: true,
    permitUserEnvironment: 'disabled',
    usePam: 'disabled',
    activeProxyEnv: null,
    activeNoProxy: null,
    effectiveForPort: false,
    canConfigureSshd: true,
  })
  const enablePermit = vi.spyOn(desktop, 'enablePermitUserEnvironment').mockResolvedValue({
    envFileExists: true,
    envFileManaged: true,
    permitUserEnvironment: 'enabled',
    usePam: 'disabled',
    activeProxyEnv: 'http://127.0.0.1:17892',
    activeNoProxy: 'localhost,127.0.0.1,::1',
    effectiveForPort: true,
    canConfigureSshd: true,
  })
  const cancel = vi.spyOn(desktop, 'cancelDiagnosis').mockResolvedValue()
  const disconnect = vi.spyOn(desktop, 'disconnect')
  const props = { mode: 'remote' as const, server, operationId: 'op', close: vi.fn(), apply: vi.fn() }
  const view = render(<DiagnosticsDialog {...props} diagnostics={{ run }} />)
  fireEvent.click(screen.getByRole('button', { name: '开始检查' }))
  expect(await screen.findByText(/检测到 sshd 未开启 PermitUserEnvironment/)).toBeTruthy()
  expect(screen.getByRole('button', { name: /复制安全修复命令/ })).toBeTruthy()
  fireEvent.click(screen.getByRole('button', { name: '一键开启并验证' }))
  await waitFor(() => expect(enablePermit).toHaveBeenCalledWith(server.id, 'op'))
  expect(await screen.findByText(/请重载或重连 Antigravity/)).toBeTruthy()
  fireEvent.click(await screen.findByRole('button', { name: '取消诊断' }))
  await waitFor(() => expect(cancel).toHaveBeenCalledWith('run'))
  expect(disconnect).not.toHaveBeenCalled()
  view.rerender(<DiagnosticsDialog {...props} diagnostics={{ run: { ...run, phase: 'finished', elapsedMs: 30,
    result: { outcome: 'targetRejected', httpStatus: 403 } } }} />)
  expect(screen.getByText('目标站点拒绝请求 · HTTP 403')).toBeTruthy()
})
