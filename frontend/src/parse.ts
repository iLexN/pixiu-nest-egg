/** Input-side parsing helpers (display formatting lives in format.ts). */

/** Blank/non-numeric input is `null` so the API sees an absent field. */
export function numOrNull(raw: string | number | null | undefined): number | null {
  const text = String(raw ?? '').trim()
  if (text === '') return null
  const parsed = Number(text)
  return Number.isFinite(parsed) ? parsed : null
}

/** Blank/whitespace input is `null`; otherwise the trimmed text. */
export function strOrNull(raw: string | number | null | undefined): string | null {
  const text = String(raw ?? '').trim()
  return text === '' ? null : text
}
