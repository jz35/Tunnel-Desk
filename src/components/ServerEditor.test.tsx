import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeAll, expect, it, vi } from 'vitest'
import { desktop } from '../api/desktop'
import { ServerEditor } from './ServerEditor'
import { server } from '../state/fixtures'

beforeAll(() => {
  Object.defineProperty(HTMLDialogElement.prototype, 'showModal', { configurable: true, value(this: HTMLDialogElement) { this.open = true } })
  Object.defineProperty(HTMLDialogElement.prototype, 'close', { configurable: true, value(this: HTMLDialogElement) { this.open = false } })
})
afterEach(() => { cleanup(); vi.restoreAllMocks() })

it('submits a password only when explicitly set to store it', async () => {
  const save = vi.fn(async () => {})
  render(<ServerEditor server={server} defaults={server.proxy} active={false} close={vi.fn()} save={save} />)
  fireEvent.change(screen.getByLabelText('凭据'), { target: { value: 'replace' } })
  fireEvent.change(screen.getByLabelText('SSH 密码'), { target: { value: 'test-value' } })
  fireEvent.click(screen.getByRole('button', { name: '保存服务器' }))
  await waitFor(() => expect(save).toHaveBeenCalledWith(expect.objectContaining({ authMethod: 'password' }), { kind: 'replace', secret: 'test-value' }))
  expect((screen.getByLabelText('SSH 密码') as HTMLInputElement).value).toBe('')
})

it('keeps the current input when saving encounters a revision conflict', async () => {
  const save = vi.fn(async () => { throw { code: 'revisionConflict' } })
  render(<ServerEditor server={server} defaults={server.proxy} active={false} close={vi.fn()} save={save} />)
  fireEvent.change(screen.getByLabelText('服务器名称'), { target: { value: '本次编辑' } })
  fireEvent.click(screen.getByRole('button', { name: '保存服务器' }))
  expect(await screen.findByRole('alert')).toBeTruthy()
  expect((screen.getByLabelText('服务器名称') as HTMLInputElement).value).toBe('本次编辑')
})

it('fills local proxy settings from detected proxy suggestions', async () => {
  vi.spyOn(desktop, 'detectProxies').mockResolvedValue([
    { label: 'v2rayN SOCKS5', loopbackHost: '127.0.0.1', port: 10808, protocol: 'socks5' },
  ])
  render(<ServerEditor server={server} defaults={server.proxy} active={false} close={vi.fn()} save={vi.fn(async () => {})} />)
  fireEvent.click(screen.getByRole('button', { name: '自动探测本机代理' }))
  const pill = await screen.findByRole('button', { name: /v2rayN SOCKS5/ })
  fireEvent.click(pill)
  expect((screen.getByLabelText('本机代理端口') as HTMLInputElement).value).toBe('10808')
  expect((screen.getByLabelText('代理协议') as HTMLSelectElement).value).toBe('socks5')
})

it('supports system ssh-agent authentication without requiring key path or stored secret', async () => {
  const save = vi.fn(async () => {})
  render(<ServerEditor defaults={server.proxy} active={false} close={vi.fn()} save={save} />)
  fireEvent.change(screen.getByLabelText('服务器名称'), { target: { value: 'Agent Host' } })
  fireEvent.change(screen.getByLabelText('SSH 地址'), { target: { value: '10.0.0.5' } })
  fireEvent.change(screen.getByLabelText('用户名'), { target: { value: 'ubuntu' } })
  fireEvent.change(screen.getByLabelText('认证方式'), { target: { value: 'agent' } })
  fireEvent.click(screen.getByRole('button', { name: '保存服务器' }))
  await waitFor(() => expect(save).toHaveBeenCalledWith(
    expect.objectContaining({ authMethod: 'agent', keyPath: null }),
    { kind: 'keep' },
  ))
})

it('configures an optional ProxyJump bastion host', async () => {
  const save = vi.fn(async () => {})
  render(<ServerEditor defaults={server.proxy} active={false} close={vi.fn()} save={save} />)
  fireEvent.change(screen.getByLabelText('服务器名称'), { target: { value: 'Cluster GPU' } })
  fireEvent.change(screen.getByLabelText('SSH 地址'), { target: { value: '10.0.1.9' } })
  fireEvent.change(screen.getByLabelText('用户名'), { target: { value: 'researcher' } })
  fireEvent.change(screen.getByLabelText('认证方式'), { target: { value: 'agent' } })
  fireEvent.click(screen.getByLabelText('通过跳板机连接 (ProxyJump)'))
  fireEvent.change(screen.getByLabelText('跳板机地址'), { target: { value: 'bastion.example' } })
  fireEvent.change(screen.getByLabelText('跳板机端口'), { target: { value: '2222' } })
  fireEvent.change(screen.getByLabelText('跳板机用户名'), { target: { value: 'jump' } })
  fireEvent.click(screen.getByRole('button', { name: '保存服务器' }))
  await waitFor(() => expect(save).toHaveBeenCalledWith(
    expect.objectContaining({
      jumpHost: {
        host: 'bastion.example',
        sshPort: 2222,
        username: 'jump',
        authMethod: 'agent',
        keyPath: null,
      },
    }),
    { kind: 'keep' },
  ))
})

it('configures remote env sync and password-auth auto SSH key setup options', async () => {
  const save = vi.fn(async () => {})
  render(<ServerEditor server={server} defaults={server.proxy} active={false} close={vi.fn()} save={save} />)
  fireEvent.click(screen.getByLabelText(/同步代理到远端 ~\/\.ssh\/environment/))
  fireEvent.click(screen.getByLabelText(/首次密码连接成功后自动配置免密公钥与本机 ~\/\.ssh\/config/))
  fireEvent.click(screen.getByRole('button', { name: '保存服务器' }))
  await waitFor(() => expect(save).toHaveBeenCalledWith(
    expect.objectContaining({ syncRemoteEnv: true, autoSetupSshKey: true }),
    { kind: 'keep' },
  ))
})
