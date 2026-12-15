import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { ConnectionPanel } from './ConnectionPanel'
import { idle, server } from '../state/fixtures'

afterEach(cleanup)

it('shows an established tunnel separately from an unverified proxy', () => {
  const action = vi.fn()
  render(<ConnectionPanel server={server} snapshot={{ ...idle, state: 'connected', operationId: 'op', health: 'unverified' }}
    busy={false} connect={action} disconnect={action} edit={action} remove={action} forget={action} local={action} diagnose={action} commands={action} setupKey={action} />)
  expect(screen.getByText('隧道已连接')).toBeTruthy()
  expect(screen.getByText('代理未验证')).toBeTruthy()
  expect(screen.queryByText('代理可用')).toBeNull()
})

it('lets the user cancel while the backend is connecting', () => {
  const cancel = vi.fn()
  const action = vi.fn()
  render(<ConnectionPanel server={server} snapshot={{ ...idle, state: 'connecting', operationId: 'op' }}
    busy={false} connect={action} disconnect={cancel} edit={action} remove={action} forget={action} local={action} diagnose={action} commands={action} setupKey={action} />)
  fireEvent.click(screen.getByRole('button', { name: '取消连接' }))
  expect(cancel).toHaveBeenCalledOnce()
})

it('displays live traffic rates, totals, and active channels when connected', () => {
  const action = vi.fn()
  render(<ConnectionPanel
    server={server}
    snapshot={{ ...idle, state: 'connected', operationId: 'op', health: 'healthy' }}
    traffic={{
      latest: {
        serverId: server.id,
        operationId: 'op',
        bytesUp: '2048',
        bytesDown: '1048576',
        rateUpBps: 512,
        rateDownBps: 2048,
        activeChannels: 3,
        sampledAt: '2026-12-13T00:00:00Z',
      },
      history: [{ up: 100, down: 500 }, { up: 512, down: 2048 }],
    }}
    busy={false} connect={action} disconnect={action} edit={action} remove={action} forget={action} local={action} diagnose={action} commands={action} setupKey={action} />)
  expect(screen.getByText('实时流量')).toBeTruthy()
  expect(screen.getByText('2.00 KB/s')).toBeTruthy()
  expect(screen.getByText('512 B/s')).toBeTruthy()
  expect(screen.getByText('活跃通道: 3')).toBeTruthy()
})

it('shows configured jump host details in the route and session panels', () => {
  const action = vi.fn()
  render(<ConnectionPanel
    server={{
      ...server,
      jumpHost: { host: 'bastion.corp', sshPort: 2222, username: 'jump', authMethod: 'agent', keyPath: null },
    }}
    snapshot={idle}
    busy={false} connect={action} disconnect={action} edit={action} remove={action} forget={action} local={action} diagnose={action} commands={action} setupKey={action} />)
  expect(screen.getByText('经 jump@bastion.corp:2222')).toBeTruthy()
  expect(screen.getByText('跳板机')).toBeTruthy()
  expect(screen.getByText('jump@bastion.corp:2222')).toBeTruthy()
})

it('shows remote env warning with one-click enable, quick fix action, and SSH key setup when connected', () => {
  const action = vi.fn()
  const openIde = vi.fn()
  const enablePermitEnv = vi.fn()
  const setupKey = vi.fn()
  render(<ConnectionPanel
    server={{ ...server, syncRemoteEnv: true }}
    snapshot={{
      ...idle,
      state: 'connected',
      operationId: 'op',
      health: 'healthy',
      remoteEnvStatus: {
        synced: true,
        permitUserEnvironment: 'disabled',
        usePam: 'disabled',
        effectiveInSession: false,
        canConfigureSshd: true,
      },
      keySetupStatus: {
        keyPath: '/home/u/.ssh/id_ed25519',
        createdNewKey: true,
        remoteKeyAdded: true,
        sshConfigPath: '/home/u/.ssh/config',
        sshConfigAlias: 'fyp-server01',
        sshConfigUpdated: true,
        switchedToPrivateKey: true,
        remoteForwardConflict: true,
      },
    }}
    busy={false} connect={action} disconnect={action} edit={action} remove={action} forget={action} local={action} diagnose={action} commands={action} openIdeCommands={openIde} enablePermitEnv={enablePermitEnv} setupKey={setupKey} />)
  expect(screen.getByText(/PermitUserEnvironment yes/)).toBeTruthy()
  fireEvent.click(screen.getByRole('button', { name: '一键开启 PermitUserEnvironment' }))
  expect(enablePermitEnv).toHaveBeenCalledOnce()
  fireEvent.click(screen.getByRole('button', { name: '查看修复命令' }))
  expect(openIde).toHaveBeenCalledOnce()
  expect(screen.getByText(/ssh fyp-server01/)).toBeTruthy()
  expect(screen.getByText(/RemoteForward/)).toBeTruthy()
  fireEvent.click(screen.getByRole('button', { name: '配置免密私钥 & SSH Config' }))
  expect(setupKey).toHaveBeenCalledOnce()
})

it('warns when permitUserEnvironment is unknown and proxy is not active in session', () => {
  const action = vi.fn()
  render(<ConnectionPanel
    server={{ ...server, syncRemoteEnv: true }}
    snapshot={{
      ...idle,
      state: 'connected',
      operationId: 'op',
      health: 'healthy',
      remoteEnvStatus: {
        synced: true,
        permitUserEnvironment: 'unknown',
        usePam: 'unknown',
        effectiveInSession: false,
        canConfigureSshd: false,
      },
    }}
    busy={false} connect={action} disconnect={action} edit={action} remove={action} forget={action} local={action} diagnose={action} commands={action} setupKey={action} />)
  expect(screen.getByRole('alert').textContent).toContain('无法确认远端 sshd 是否启用 PermitUserEnvironment')
  expect(screen.queryByRole('button', { name: '一键开启 PermitUserEnvironment' })).toBeNull()
})
