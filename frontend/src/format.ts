/** Display rounding only: stored values keep their full precision. */

import type { components } from './api-types'

const money = new Intl.NumberFormat('en-US', {
  minimumFractionDigits: 2,
  maximumFractionDigits: 2,
})

const price = new Intl.NumberFormat('en-US', {
  minimumFractionDigits: 2,
  maximumFractionDigits: 4,
})

const shares = new Intl.NumberFormat('en-US', {
  maximumFractionDigits: 4,
})

const percent = new Intl.NumberFormat('en-US', {
  style: 'percent',
  minimumFractionDigits: 3,
  maximumFractionDigits: 3,
})

const percentShort = new Intl.NumberFormat('en-US', {
  style: 'percent',
  maximumFractionDigits: 3,
})

/** Empty cells stay empty rather than showing a misleading 0. */
export function fmtMoney(value: number | null | undefined): string {
  return value === null || value === undefined ? '' : money.format(value)
}

export function fmtPrice(value: number | null | undefined): string {
  return value === null || value === undefined ? '' : price.format(value)
}

/** A bulk 現價 report as one inline message:
 * `已更新 N 支股票現價；…`. Empty report sections are skipped. */
export function fmtPriceReport(report: components['schemas']['PriceReport']): string {
  const parts = [`已更新 ${report.updated.length} 支股票現價`]
  if (report.fx !== null) {
    parts.push(`美元匯率 ${fmtPrice(report.fx)}`)
  }
  if (report.unmatched.length > 0) {
    parts.push(`找不到股票：${report.unmatched.join('、')}`)
  }
  if (report.failed.length > 0) {
    const symbols = report.failed
      .map((entry) => entry.symbol)
      .filter(Boolean)
      .join('、')
    parts.push(symbols ? `抓取失敗：${symbols}` : `抓取失敗 ${report.failed.length} 筆`)
  }
  if (report.invalid.length > 0) {
    parts.push(`無效項目 ${report.invalid.length} 筆`)
  }
  if (report.not_updated.length > 0) {
    parts.push(`未更新：${report.not_updated.join('、')}`)
  }
  return parts.join('；')
}

const fixedPrice = new Map<number, Intl.NumberFormat>()

/** Price with exactly `digits` decimals, e.g. 持倉總覽 平均單價 (HK 3, US 2). */
export function fmtPriceDigits(value: number | null | undefined, digits: number): string {
  if (value === null || value === undefined) return ''
  let formatter = fixedPrice.get(digits)
  if (!formatter) {
    formatter = new Intl.NumberFormat('en-US', {
      minimumFractionDigits: digits,
      maximumFractionDigits: digits,
    })
    fixedPrice.set(digits, formatter)
  }
  return formatter.format(value)
}

export function fmtShares(value: number | null | undefined): string {
  return value === null || value === undefined ? '' : shares.format(value)
}

export function fmtPercent(value: number | null | undefined): string {
  return value === null || value === undefined ? '' : percent.format(value)
}

/** Like `fmtPercent` but drops trailing zeros — 0.25 → "25%", 0.325 → "32.5%". */
export function fmtPercentShort(value: number | null | undefined): string {
  return value === null || value === undefined ? '' : percentShort.format(value)
}

export function fmtDateTime(value: string | null | undefined): string {
  if (!value) return ''
  const parsed = new Date(value)
  return Number.isNaN(parsed.getTime()) ? value : parsed.toLocaleString()
}

/** A timestamp as `YYYY-MM-DD HH:mm` in local time, e.g. 目標 最後更新; empty when absent or unparseable. */
export function fmtDateTimeMinute(value: string | null | undefined): string {
  if (!value) return ''
  const parsed = new Date(value)
  if (Number.isNaN(parsed.getTime())) return ''
  const hour = `${parsed.getHours()}`.padStart(2, '0')
  const minute = `${parsed.getMinutes()}`.padStart(2, '0')
  return `${toIso(parsed)} ${hour}:${minute}`
}

export function signClass(value: number | null | undefined): string {
  if (value === null || value === undefined || value === 0) return ''
  return value > 0 ? 'positive' : 'negative'
}

/** A cost metric's delta (支出, 生活平均支出): spending less is the improvement, so the
 * sign inverts. Values in the `0…tolerance` band stay uncoloured — the 2% inflation allowance. */
export function costClass(value: number | null | undefined, tolerance = 0): string {
  if (value === null || value === undefined || value === 0) return ''
  if (value < 0) return 'positive'
  return value > tolerance ? 'negative' : ''
}

/** Green when `value` beats `reference` (now vs. last month), red when worse. */
export function compareClass(
  value: number | null | undefined,
  reference: number | null | undefined,
): string {
  if (value === null || value === undefined || reference === null || reference === undefined) {
    return ''
  }
  return signClass(value - reference)
}

/** A `percent / amount` pair like the 上月/最高 cells; `—` for missing parts. */
export function fmtFigures(
  percent: number | null | undefined,
  amount: number | null | undefined,
): string {
  return `${fmtPercent(percent) || '—'} / ${fmtMoney(amount) || '—'}`
}

/** Bank codes used by the deposit list; unknown codes display as-is. */
const BANK_NAMES: Record<string, string> = {
  SC: '渣打',
  HS: '恒生',
}

export function fmtBank(code: string | null | undefined): string {
  if (!code) return ''
  const name = BANK_NAMES[code]
  return name ? `${name} (${code})` : code
}

export function fmtBankName(code: string | null | undefined): string {
  if (!code) return ''
  return BANK_NAMES[code] ?? code
}

export function googleCalendarUrl(event: {
  title: string
  date: string
  lines: [string, string][]
  src?: string | null
}): string {
  const [year, month, day] = event.date.split('-').map(Number)
  const next = new Date(Date.UTC(year, month - 1, day + 1))
  const end = `${next.getUTCFullYear()}${`${next.getUTCMonth() + 1}`.padStart(2, '0')}${`${next.getUTCDate()}`.padStart(2, '0')}`
  const details = event.lines
    .filter(([, value]) => value !== '')
    .map(([label, value]) => `${label}: ${value}`)
    .join('\n')
  const params = new URLSearchParams({
    action: 'TEMPLATE',
    text: event.title,
    dates: `${event.date.replaceAll('-', '')}/${end}`,
    details,
  })
  if (event.src) params.append('src', event.src)
  return `https://calendar.google.com/calendar/render?${params}`
}

export function todayIso(): string {
  const now = new Date()
  return toIso(now)
}

function toIso(date: Date): string {
  const month = `${date.getMonth() + 1}`.padStart(2, '0')
  const day = `${date.getDate()}`.padStart(2, '0')
  return `${date.getFullYear()}-${month}-${day}`
}

/** Month-level values display as YYYY-MM; the day is dropped. */
export function fmtMonth(value: string | null | undefined): string {
  return value?.slice(0, 7) ?? ''
}

/** `date` (YYYY-MM-DD) shifted by whole years, for suggested next-due dates. */
export function shiftYearIso(date: string, years: number): string {
  const shifted = new Date(`${date}T00:00:00`)
  shifted.setFullYear(shifted.getFullYear() + years)
  return toIso(shifted)
}
