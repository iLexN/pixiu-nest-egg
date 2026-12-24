# Spec Delta

## ADDED Requirements

### Requirement: Bank rollup share
Each bank group of the bank rollup SHALL report its share: its Σ principal ÷ the total active principal, unrounded, absent when the total active principal is 0. The 銀行分佈 table SHALL show the share as a last column 佔比 (銀行 | 合計 | 利息 | 定期 | 佔比), a percentage to 3 decimal places, `—` when absent.

#### Scenario: Share of the active principal
- **WHEN** active deposits carry banks `SC` (Σ principal 365,000) and `HS` (Σ principal 80,000)
- **THEN** the `SC` group's share is 365,000 ÷ 445,000 and the `HS` group's share is 80,000 ÷ 445,000

#### Scenario: 銀行分佈 shows each bank's 佔比
- **WHEN** the active principal is SC 225,000 and HS 183,000
- **THEN** 銀行分佈 shows the columns 銀行 | 合計 | 利息 | 定期 | 佔比, with 佔比 `55.147%` for SC and `44.853%` for HS

#### Scenario: No active principal leaves the share absent
- **WHEN** every active deposit's principal is empty or 0
- **THEN** each bank group's share is absent and 佔比 shows `—`
