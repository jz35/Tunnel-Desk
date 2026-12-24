import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeAll, expect, it, vi } from 'vitest'
import { desktop } from '../api/desktop'
import { I18nProvider } from '../i18n'
import { server } from '../state/fixtures'
import type { RemoteToolsInspection, ToolInstallSnapshot } from '../types/contracts'
import { RemoteToolsDialog } from './RemoteToolsDialog'

beforeAll(() => {
  Object.defineProperty(HTMLDialogElement.prototype, 'showModal', {
    configurable: true,
    value(this: HTMLDialogElement) { this.open = true },
  })
  Object.defineProperty(HTMLDialogElement.prototype, 'close', {
    configurable: true,
    value(this: HTMLDialogElement) { this.open = false },
  })
})

afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
})

const sampleInspection: RemoteToolsInspection = {
  system: {
    os: 'linux',
    arch: 'x86_64',
    packageManager: 'apt',
    isRoot: true,
    hasPasswordlessSudo: false,
    shell: '/bin/bash',
  },
  proxyUrl: 'http://127.0.0.1:17892',
  tools: [
    {
      id: 'git',
      category: 'essentials',
      installed: true,
      version: 'git version 2.34.1',
      path: '/usr/bin/git',
      requires: [],
      requiresPrivilege: true,
      touchesShellRc: false,
      canInstall: true,
      blockedReason: null,
      previewCommand: 'apt-get update && apt-get install -y git',
    },
    {
      id: 'tmux',
      category: 'essentials',
      installed: false,
      version: null,
      path: null,
      requires: [],
      requiresPrivilege: true,
      touchesShellRc: false,
      canInstall: true,
      blockedReason: null,
      previewCommand: 'apt-get update && apt-get install -y tmux',
    },
    {
      id: 'node',
      category: 'ai',
      installed: false,
      version: null,
      path: null,
      requires: [],
      requiresPrivilege: false,
      touchesShellRc: false,
      canInstall: true,
      blockedReason: null,
      previewCommand: 'Download Node.js v22.14.0',
    },
    {
      id: 'codex',
      category: 'ai',
      installed: false,
      version: null,
      path: null,
      requires: ['node'],
      requiresPrivilege: false,
      touchesShellRc: false,
      canInstall: true,
      blockedReason: null,
      previewCommand: 'npm install -g @openai/codex',
    },
    {
      id: 'uv',
      category: 'ml',
      installed: false,
      version: null,
      path: null,
      requires: [],
      requiresPrivilege: false,
      touchesShellRc: false,
      canInstall: true,
      blockedReason: null,
      previewCommand: 'curl -fsSL https://astral.sh/uv/install.sh | sh',
    },
    {
      id: 'miniconda',
      category: 'ml',
      installed: false,
      version: null,
      path: null,
      requires: [],
      requiresPrivilege: false,
      touchesShellRc: false,
      canInstall: true,
      blockedReason: null,
      previewCommand: 'Miniconda3-latest-Linux-x86_64.sh -b -u -p "$HOME/miniconda3"',
    },
  ],
}

it('auto-selects missing Node.js dependency when Codex CLI is checked, streams logs, and supports cancellation', async () => {
  vi.spyOn(desktop, 'inspectRemoteTools').mockResolvedValue(sampleInspection)
  const startSpy = vi.spyOn(desktop, 'startToolInstall').mockResolvedValue('run-1')
  const initialSnap: ToolInstallSnapshot = {
    runId: 'run-1',
    serverId: server.id,
    operationId: 'op-1',
    attemptId: 1,
    phase: 'running',
    currentTool: 'node',
    steps: [
      { id: 'node', state: 'running', exitCode: null, error: null },
      { id: 'codex', state: 'pending', exitCode: null, error: null },
    ],
    logs: ['==> Downloading Node.js v22.14.0'],
    error: null,
  }
  vi.spyOn(desktop, 'toolInstallSnapshot').mockResolvedValue(initialSnap)
  const cancelSpy = vi.spyOn(desktop, 'cancelToolInstall').mockResolvedValue()

  let emitUpdate: ((event: { payload: ToolInstallSnapshot }) => void) | null = null
  vi.spyOn(desktop, 'listen').mockImplementation(async (eventName, handler) => {
    if (eventName === 'tool_install_updated') {
      emitUpdate = handler as unknown as typeof emitUpdate
    }
    return () => {}
  })

  render(
    <I18nProvider>
      <RemoteToolsDialog server={server} operationId="op-1" close={vi.fn()} />
    </I18nProvider>,
  )

  expect(await screen.findByText('git version 2.34.1')).toBeTruthy()
  const codexBox = screen.getByRole('checkbox', { name: 'Codex CLI' }) as HTMLInputElement
  const nodeBox = screen.getByRole('checkbox', { name: 'Node.js (LTS)' }) as HTMLInputElement
  expect(nodeBox.checked).toBe(false)

  fireEvent.click(codexBox)
  expect(codexBox.checked).toBe(true)
  expect(nodeBox.checked).toBe(true)

  fireEvent.click(screen.getByRole('button', { name: 'Install selected (2)' }))
  await waitFor(() => expect(startSpy).toHaveBeenCalledWith(server.id, 'op-1', expect.arrayContaining(['node', 'codex'])))
  expect(await screen.findByText(/Downloading Node\.js v22\.14\.0/)).toBeTruthy()

  await act(async () => {
    emitUpdate?.({
      payload: {
        ...initialSnap,
        logs: [...initialSnap.logs, '==> Installing @openai/codex globally'],
      },
    })
  })
  expect(await screen.findByText(/Installing @openai\/codex globally/)).toBeTruthy()

  fireEvent.click(screen.getByRole('button', { name: 'Cancel install' }))
  await waitFor(() => expect(cancelSpy).toHaveBeenCalledWith('run-1'))
})
