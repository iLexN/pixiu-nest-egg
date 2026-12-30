# asset-trend Specification

## Purpose

Presents a compact visual history of monthly asset totals so recent changes in
總數 and 流動資產 are visible alongside the other 總覽 reviews.

## Requirements

### Requirement: Recent-month asset chart card

The 總覽 → 趨勢 page SHALL show a full-width **資產趨勢** card as its first
card, containing one line chart with separate 總數 and 流動資產 series.

#### Scenario: Open the trend page

- **WHEN** the user opens 總覽 → 趨勢 with stored month rows available
- **THEN** the first card is full-width, titled 資產趨勢, and shows both asset
  series on one line chart

### Requirement: Seven-row chart window

The chart SHALL use the seven most recent stored month rows in chronological
order and each row's effective `total_assets` and `liquid_assets`. Fewer than
seven stored rows SHALL all be shown.

#### Scenario: More than seven stored rows

- **WHEN** more than seven stored month rows are returned
- **THEN** only the seven most recent rows appear, ordered oldest to newest

#### Scenario: Fewer than seven stored rows

- **WHEN** fewer than seven stored month rows are returned
- **THEN** every returned row appears in chronological order

#### Scenario: No stored rows

- **WHEN** no stored month rows are returned
- **THEN** the card shows a no-data placeholder instead of an empty chart

### Requirement: Chart legend and hover values

The chart SHALL show a legend naming 總數 and 流動資產. Hovering a month SHALL
show its label and both asset values; an absent value SHALL display as `—` and
SHALL NOT be plotted as zero.

#### Scenario: Hover a populated month

- **WHEN** the user hovers a month with both effective asset totals
- **THEN** the tooltip shows the month and the two formatted values

#### Scenario: Hover a month with an absent total

- **WHEN** the user hovers a month whose 總數 or 流動資產 is absent
- **THEN** the absent value displays as `—` and its line has a gap at that month
