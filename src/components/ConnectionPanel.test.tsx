import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { ConnectionPanel } from './ConnectionPanel'
import { idle, server } from '../state/fixtures'

afterEach(cleanup)

it('shows an established tunnel separately from an unverified proxy', () => {
  const action = vi.fn()
  render(<ConnectionPanel server={server} snapshot={{ ...idle, state: 'connected', operationId: 'op', health: 'unverified' }}
    busy={false} connect={action} disconnect={action} edit={action} remove={action} forget={action} local={action} diagnose={action} commands={action} />)
  expect(screen.getByText('隧道已连接')).toBeTruthy()
  expect(screen.getByText('代理未验证')).toBeTruthy()
  expect(screen.queryByText('代理可用')).toBeNull()
})

it('lets the user cancel while the backend is connecting', () => {
  const cancel = vi.fn()
  const action = vi.fn()
  render(<ConnectionPanel server={server} snapshot={{ ...idle, state: 'connecting', operationId: 'op' }}
    busy={false} connect={action} disconnect={cancel} edit={action} remove={action} forget={action} local={action} diagnose={action} commands={action} />)
  fireEvent.click(screen.getByRole('button', { name: '取消连接' }))
  expect(cancel).toHaveBeenCalledOnce()
})
