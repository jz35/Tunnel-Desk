import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeAll, expect, it, vi } from 'vitest'
import { desktop } from '../api/desktop'
import { server } from '../state/fixtures'
import { SshConfigImportDialog } from './SshConfigImportDialog'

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

it('scans ssh config, skips already-added by default, and batch-saves with incrementing remote ports', async () => {
  vi.spyOn(desktop, 'scanSshConfig').mockResolvedValue([
    {
      alias: 'existing-box',
      host: '10.0.0.1',
      sshPort: 22,
      username: 'ubuntu',
      keyPath: null,
      proxyJump: null,
      jumpSuggestion: null,
      alreadyExists: true,
    },
    {
      alias: 'gpu-1',
      host: '10.0.0.2',
      sshPort: 2222,
      username: 'researcher',
      keyPath: '/home/u/.ssh/id_ed25519',
      proxyJump: 'bastion',
      jumpSuggestion: {
        host: 'bastion.example.com',
        sshPort: 22,
        username: 'ops',
        keyPath: null,
      },
      alreadyExists: false,
    },
    {
      alias: 'gpu-2',
      host: '10.0.0.3',
      sshPort: 22,
      username: null,
      keyPath: null,
      proxyJump: null,
      jumpSuggestion: null,
      alreadyExists: false,
    },
  ])
  const save = vi.spyOn(desktop, 'save').mockResolvedValue({ value: server, cleanupPending: false })
  const onImported = vi.fn(async () => {})

  render(<SshConfigImportDialog defaults={server.proxy} close={vi.fn()} onImported={onImported} />)

  await waitFor(() => expect(screen.getByText('gpu-1')).toBeTruthy())
  expect(screen.getByRole('button', { name: '导入所选 (2)' })).toBeTruthy()

  fireEvent.change(screen.getByLabelText('默认用户名（配置缺少 User 时使用）'), { target: { value: 'alice' } })
  fireEvent.click(screen.getByRole('button', { name: '导入所选 (2)' }))

  await waitFor(() => expect(save).toHaveBeenCalledTimes(2))
  expect(save).toHaveBeenNthCalledWith(
    1,
    expect.objectContaining({
      name: 'gpu-1',
      host: '10.0.0.2',
      sshPort: 2222,
      username: 'researcher',
      authMethod: 'privateKey',
      keyPath: '/home/u/.ssh/id_ed25519',
      jumpHost: {
        host: 'bastion.example.com',
        sshPort: 22,
        username: 'ops',
        authMethod: 'agent',
        keyPath: null,
      },
      remotePort: 17892,
    }),
    { kind: 'keep' },
  )
  expect(save).toHaveBeenNthCalledWith(
    2,
    expect.objectContaining({
      name: 'gpu-2',
      host: '10.0.0.3',
      sshPort: 22,
      username: 'alice',
      authMethod: 'password',
      keyPath: null,
      remotePort: 17893,
    }),
    { kind: 'keep' },
  )
  await waitFor(() => expect(onImported).toHaveBeenCalledWith(2, server.id))
})
