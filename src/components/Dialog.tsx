import { useEffect, useId, useRef } from 'react'
import type { ReactNode } from 'react'
import { CloseIcon } from './Icons'

export function Dialog({ title, close, busy, children }: { title: string; close: () => void; busy?: boolean; children: ReactNode }) {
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
      <button className="icon-button" type="button" title="关闭" aria-label="关闭" onClick={close} disabled={busy}><CloseIcon size={16} /></button>
    </header>
    {children}
  </dialog>
}
