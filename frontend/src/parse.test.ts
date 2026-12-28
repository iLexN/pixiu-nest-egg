import { describe, expect, it } from 'vitest'
import { numOrNull, strOrNull } from './parse'

describe('numOrNull', () => {
  it('parses a numeric string', () => {
    expect(numOrNull('1.5')).toBe(1.5)
  })
  it('parses a number', () => {
    expect(numOrNull(42)).toBe(42)
  })
  it('trims surrounding whitespace before parsing', () => {
    expect(numOrNull('  2.5  ')).toBe(2.5)
  })
  it('returns null for blank input', () => {
    expect(numOrNull('')).toBeNull()
  })
  it('returns null for whitespace-only input', () => {
    expect(numOrNull('   ')).toBeNull()
  })
  it('returns null for non-numeric text', () => {
    expect(numOrNull('abc')).toBeNull()
  })
  it('returns null for non-finite input', () => {
    expect(numOrNull('Infinity')).toBeNull()
  })
  it('returns null for null and undefined', () => {
    expect(numOrNull(null)).toBeNull()
    expect(numOrNull(undefined)).toBeNull()
  })
})

describe('strOrNull', () => {
  it('returns the trimmed text', () => {
    expect(strOrNull('  hello  ')).toBe('hello')
  })
  it('stringifies a number', () => {
    expect(strOrNull(7)).toBe('7')
  })
  it('returns null for blank input', () => {
    expect(strOrNull('')).toBeNull()
  })
  it('returns null for whitespace-only input', () => {
    expect(strOrNull('   ')).toBeNull()
  })
  it('returns null for null and undefined', () => {
    expect(strOrNull(null)).toBeNull()
    expect(strOrNull(undefined)).toBeNull()
  })
})
