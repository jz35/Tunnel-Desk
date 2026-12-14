import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest'
import { describeError, desktop } from '../api/desktop'
import { ActivityLog } from '../components/ActivityLog'
import { ConnectionPanel } from '../components/ConnectionPanel'
import { DiagnosticsDialog } from '../components/DiagnosticsDialog'
import { HostKeyDialog } from '../components/HostKeyDialog'
import { ProxyCommandsDialog } from '../components/ProxyCommandsDialog'
import { ServerEditor } from '../components/ServerEditor'
import { ServerSidebar } from '../components/ServerSidebar'
import { SettingsDialog } from '../components/SettingsDialog'
import { idle, server as baseServer } from '../state/fixtures'
import type { PendingHostKey } from '../types/contracts'
import { cleanupText, failureText } from '../utils/format'
import { validateDraft, validateSettings } from '../utils/validation'
import { I18nProvider, messages } from './index'

const englishServer = { ...baseServer, name: 'GPU Cluster' }
const hasCjk = (text: string | null | undefined) => Boolean(text && /[\u4e00-\u9fff]/.test(text))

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
  window.localStorage.clear()
  vi.restoreAllMocks()
})

describe('i18n dictionary parity and helper formatting', () => {
  it('keeps identical keys across zh-CN and en-US lookup tables', () => {
    const zh = messages['zh-CN']
    const en = messages['en-US']
    expect(Object.keys(zh.states).sort()).toEqual(Object.keys(en.states).sort())
    expect(Object.keys(zh.outcomes).sort()).toEqual(Object.keys(en.outcomes).sort())
    expect(Object.keys(zh.failures).sort()).toEqual(Object.keys(en.failures).sort())
    expect(Object.keys(zh.errors).sort()).toEqual(Object.keys(en.errors).sort())
  })

  it('formats errors, failures, cleanup notices, and validation in both locales', () => {
    expect(describeError({ code: 'connectionActive' }, undefined, 'zh-CN')).toContain('请先断开')
    expect(describeError({ code: 'connectionActive' }, undefined, 'en-US')).toContain('Disconnect this server')

    expect(failureText('listenerAddressMismatch', 'zh-CN')).toContain('GatewayPorts')
    expect(failureText('listenerAddressMismatch', 'en-US')).toContain('GatewayPorts')

    expect(cleanupText({ localCleanupComplete: false, remoteListenerReleaseConfirmed: null }, 'zh-CN')).toContain('尚未确认本地')
    expect(cleanupText({ localCleanupComplete: false, remoteListenerReleaseConfirmed: null }, 'en-US')).toContain('Local tunnel resource cleanup')

    expect(() => validateDraft({ ...englishServer, name: '' }, 'zh-CN')).toThrow('请填写服务器名称')
    expect(() => validateDraft({ ...englishServer, name: '' }, 'en-US')).toThrow('Please enter the server name')

    expect(() => validateSettings({
      revision: 1,
      closeToTray: true,
      defaultProxy: englishServer.proxy,
      diagnosticUrl: 'http://example.com/',
      noProxy: 'localhost',
    }, 'zh-CN')).toThrow('HTTPS')
    expect(() => validateSettings({
      revision: 1,
      closeToTray: true,
      defaultProxy: englishServer.proxy,
      diagnosticUrl: 'http://example.com/',
      noProxy: 'localhost',
    }, 'en-US')).toThrow('HTTPS')
    expect(() => validateSettings({
      revision: 1,
      closeToTray: true,
      defaultProxy: englishServer.proxy,
      diagnosticUrl: 'https://example.com/',
      noProxy: 'localhost;whoami',
    }, 'en-US')).toThrow('NO_PROXY')
  })
})

describe('en-US component rendering and language switching', () => {
  it('renders ConnectionPanel, ServerSidebar, and ActivityLog in English with no leftover Chinese', () => {
    const noop = vi.fn()
    const view = render(
      <I18nProvider initialPreference="en-US">
        <ServerSidebar
          servers={[englishServer]}
          connections={{ [englishServer.id]: { ...idle, state: 'connected', operationId: 'op' } }}
          selected={englishServer.id}
          theme="light"
          toggleTheme={noop}
          select={noop}
          add={noop}
          importConfig={noop}
          settings={noop}
        />
        <ConnectionPanel
          server={englishServer}
          snapshot={{ ...idle, state: 'connected', operationId: 'op', health: 'healthy' }}
          busy={false}
          connect={noop}
          disconnect={noop}
          edit={noop}
          remove={noop}
          forget={noop}
          local={noop}
          diagnose={noop}
          commands={noop}
          setupKey={noop}
        />
        <ActivityLog
          activity={[{ seq: '1', serverId: englishServer.id, at: Date.now(), snapshot: { ...idle, state: 'connected', operationId: 'op', attemptId: 2 } }]}
          diagnostics={[]}
          clear={noop}
        />
      </I18nProvider>,
    )

    expect(screen.getByText('Servers')).toBeTruthy()
    expect(screen.getByText('Connected')).toBeTruthy()
    expect(screen.getByText('Proxy Healthy')).toBeTruthy()
    expect(screen.getByText('Recent Activity')).toBeTruthy()
    // Sidebar badge displays "中" intentionally as the switch-to-Chinese button label; verify main panels have no Chinese
    const mainTexts = [
      screen.getByRole('region', { name: 'Tunnel Route' }).textContent,
      screen.getByText('Recent Activity').closest('section')?.textContent,
    ]
    for (const text of mainTexts) {
      expect(hasCjk(text)).toBe(false)
    }
    expect(view.container.querySelector('.locale-toggle')?.textContent).toBe('中')
  })

  it('renders dialogs in English without leftover Chinese text', async () => {
    const noop = vi.fn(async () => {})
    vi.spyOn(desktop, 'commands').mockResolvedValue({
      enable: 'export https_proxy=http://127.0.0.1:17892',
      check: 'curl -I https://example.com',
      clear: 'unset https_proxy',
      scope: 'current shell',
      noProxy: 'localhost,127.0.0.1,::1',
      fishEnable: 'set -gx https_proxy http://127.0.0.1:17892',
      fishClear: 'set -e https_proxy',
      gitCommand: 'git -c http.proxy=http://127.0.0.1:17892 <command>',
      pipCommand: 'pip install --proxy http://127.0.0.1:17892 <package>',
      dockerHint: 'docker build --build-arg https_proxy=http://127.0.0.1:17892 .',
      huggingfaceHint: 'https_proxy=http://127.0.0.1:17892 huggingface-cli download <repo>',
      sshEnvEnable: 'cat <<EOF > ~/.ssh/environment',
      sshEnvClear: 'rm -f ~/.ssh/environment',
      sshdPermitEnvCommand: 'sudo sshd -t',
    })
    const pendingKey: PendingHostKey = {
      serverId: englishServer.id,
      operationId: 'op',
      attemptId: 1,
      requestId: 'req-1',
      host: 'server.test',
      port: 22,
      algorithm: 'ssh-ed25519',
      fingerprint: 'SHA256:abc',
      oldFingerprint: null,
      expiresAt: new Date(Date.now() + 60_000).toISOString(),
    }

    const { container } = render(
      <I18nProvider initialPreference="en-US">
        <ServerEditor server={englishServer} defaults={englishServer.proxy} active={false} close={noop} save={noop} />
        <DiagnosticsDialog mode="local" server={englishServer} operationId={null} diagnostics={{}} close={noop} apply={noop} />
        <ProxyCommandsDialog serverId={englishServer.id} close={noop} />
        <HostKeyDialog pending={pendingKey} close={noop} />
      </I18nProvider>,
    )

    await waitFor(() => expect(screen.getByText('Enable Proxy')).toBeTruthy())
    expect(screen.getByText('Edit Server')).toBeTruthy()
    expect(screen.getByText('Local Proxy Diagnostics')).toBeTruthy()
    expect(screen.getByText('Verify Server Host Key')).toBeTruthy()
    expect(hasCjk(container.textContent)).toBe(false)

    fireEvent.click(screen.getByRole('tab', { name: 'Fish' }))
    expect(screen.getByText(/set -gx https_proxy/)).toBeTruthy()
    fireEvent.click(screen.getByRole('tab', { name: 'Git & Tools' }))
    expect(screen.getByText(/huggingface-cli download/)).toBeTruthy()
    fireEvent.click(screen.getByRole('tab', { name: 'Remote IDE' }))
    expect(screen.getByText(/sudo sshd -t/)).toBeTruthy()
    expect(hasCjk(container.textContent)).toBe(false)
  })

  it('switches language via SettingsDialog and ServerSidebar toggle', async () => {
    const save = vi.fn(async () => {})
    const noop = vi.fn()
    render(
      <I18nProvider initialPreference="zh-CN">
        <ServerSidebar
          servers={[englishServer]}
          connections={{}}
          selected={englishServer.id}
          theme="light"
          toggleTheme={noop}
          select={noop}
          add={noop}
          importConfig={noop}
          settings={noop}
        />
        <SettingsDialog
          current={{
            revision: 1,
            closeToTray: true,
            defaultProxy: englishServer.proxy,
            diagnosticUrl: 'https://example.com/',
            noProxy: 'localhost,127.0.0.1,::1',
          }}
          close={noop}
          save={save}
        />
      </I18nProvider>,
    )

    expect(screen.getByRole('heading', { name: '偏好设置' })).toBeTruthy()
    fireEvent.click(screen.getByRole('button', { name: 'Switch to English' }))
    expect(screen.getByRole('heading', { name: 'Settings' })).toBeTruthy()
    expect(window.localStorage.getItem('tunneldesk.locale')).toBe('en-US')

    fireEvent.change(screen.getByLabelText('Language'), { target: { value: 'zh-CN' } })
    fireEvent.click(screen.getByRole('button', { name: 'Save Settings' }))
    await waitFor(() => expect(save).toHaveBeenCalledOnce())
    expect(screen.getByRole('heading', { name: '偏好设置' })).toBeTruthy()
    expect(window.localStorage.getItem('tunneldesk.locale')).toBe('zh-CN')
  })
})
