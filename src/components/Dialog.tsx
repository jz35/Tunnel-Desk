import { useEffect, useId, useRef } from 'react'
import type { ReactNode } from 'react'
import { useI18n } from '../i18n'
import { CloseIcon } from './Icons'

export function Dialog({ title, close, busy, children }: { title: string; close: () => void; busy?: boolean; children: ReactNode }) {
  const { t } = useI18n()
  const ref = useRef<HTMLDialogElement>(null)
  const label = useId()
  useEffect(() => {
    const dialog = ref.current!
    dialog.showModal()
    return () => { dialog.close() }
  }, [])
  return <dialog ref={ref} aria-labelledby={label} onCancel={event => {
    event.preventDefault()
    if (!busy) close()
  }}>
    <header className="dialog-heading"><h2 id={label}>{title}</h2>
      <button className="icon-button" type="button" title={t.common.close} aria-label={t.common.close} onClick={close} disabled={busy}><CloseIcon size={16} /></button>
    </header>
    {children}
  </dialog>
}
