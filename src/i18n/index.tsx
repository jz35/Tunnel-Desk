import { createContext, useCallback, useContext, useEffect, useMemo, useState } from 'react'
import type { ReactNode } from 'react'
import { desktop } from '../api/desktop'
import { messages } from './messages'
import type { Locale, LocalePreference, Messages } from './messages'

export type { Locale, LocalePreference, Messages } from './messages'
export { messages } from './messages'

const STORAGE_KEY = 'tunneldesk.locale'

export function detectSystemLocale(): Locale {
  if (typeof navigator === 'undefined') return 'zh-CN'
  const lang = navigator.language || navigator.languages?.[0] || ''
  return /^zh\b/i.test(lang) ? 'zh-CN' : 'en-US'
}

export function readLocalePreference(): LocalePreference {
  try {
    const saved = window.localStorage.getItem(STORAGE_KEY)
    if (saved === 'system' || saved === 'zh-CN' || saved === 'en-US') return saved
  } catch { /* ignore */ }
  return 'system'
}

export function resolveLocale(preference: LocalePreference): Locale {
  return preference === 'system' ? detectSystemLocale() : preference
}

type I18nValue = {
  locale: Locale
  preference: LocalePreference
  setPreference: (next: LocalePreference) => void
  toggleLocale: () => void
  t: Messages
}

// Default to zh-CN so standalone component tests without I18nProvider keep working seamlessly.
const I18nContext = createContext<I18nValue>({
  locale: 'zh-CN',
  preference: 'zh-CN',
  setPreference: () => {},
  toggleLocale: () => {},
  t: messages['zh-CN'],
})

export function I18nProvider({
  children,
  initialPreference,
}: {
  children: ReactNode
  initialPreference?: LocalePreference
}) {
  const [preference, setPreferenceState] = useState<LocalePreference>(
    () => initialPreference ?? readLocalePreference(),
  )
  const locale = resolveLocale(preference)

  const setPreference = useCallback((next: LocalePreference) => {
    setPreferenceState(next)
    try {
      window.localStorage.setItem(STORAGE_KEY, next)
    } catch { /* ignore */ }
  }, [])

  const toggleLocale = useCallback(() => {
    setPreference(locale === 'zh-CN' ? 'en-US' : 'zh-CN')
  }, [locale, setPreference])

  useEffect(() => {
    document.documentElement.lang = locale
    if (desktop.available()) {
      void desktop.setLocale(locale).catch(() => {})
    }
  }, [locale])

  const value = useMemo<I18nValue>(() => ({
    locale,
    preference,
    setPreference,
    toggleLocale,
    t: messages[locale],
  }), [locale, preference, setPreference, toggleLocale])

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>
}

export function useI18n() {
  return useContext(I18nContext)
}
