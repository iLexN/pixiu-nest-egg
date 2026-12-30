# app-navigation Specification

## Purpose

Defines the app's top-level navigation: which pages are grouped under 股票, 定期, MPF, 債券, AIA, 月結, 年結, and 家人, the labels and order of each group's sub-tabs, when the 港股/美股 market toggle is visible, and which page the app opens on.

## Requirements

### Requirement: Grouped top navigation with roll-ups under 總覽

The app SHALL present a two-level top navigation. The first level SHALL show one button per group: 總覽, 股票, 定期, MPF, 債券, AIA, 家人, and 設定, in that order. There SHALL be no top-level 月結 or 年結 group. The active group and active sub-tab SHALL each be visually marked.

#### Scenario: App loads

- **WHEN** the app loads
- **THEN** the nav shows the 總覽, 股票, 定期, MPF, 債券, AIA, 家人, and 設定 group buttons, the 總覽 group is active, and its sub-tabs 總覽, 月結, 年結, HappyPool, 評估, 趨勢 are shown

#### Scenario: Switch to the 總覽 group

- **WHEN** the user clicks the 總覽 group button
- **THEN** the 總覽 group becomes active, its sub-tabs 總覽, 月結, 年結, HappyPool, 評估, 趨勢 are shown with 總覽 active, and the 總覽 page (headline totals, asset table, 半流動資金, and the IBKR block) is shown

#### Scenario: Open 總覽 → 月結

- **WHEN** the 總覽 group is active and the user clicks the 月結 sub-tab
- **THEN** the 月結 sub-tab becomes active and the Month Stat page (monthly ledger and pool balance) is shown

#### Scenario: Open 總覽 → 年結

- **WHEN** the 總覽 group is active and the user clicks the 年結 sub-tab
- **THEN** the 年結 sub-tab becomes active and the year review page (the per-year review blocks) is shown

#### Scenario: Open 總覽 → HappyPool

- **WHEN** the 總覽 group is active and the user clicks the HappyPool sub-tab
- **THEN** the HappyPool sub-tab becomes active and the HappyPool page (the 開心Pool contribution cards and the per-year pool table) is shown

#### Scenario: Open 總覽 → 評估

- **WHEN** the 總覽 group is active and the user clicks the 評估 sub-tab
- **THEN** the 評估 sub-tab becomes active and the 評估 page (assessment cards with severity styling, or the 「一切如常 — 無需行動」 line) is shown

#### Scenario: Open 總覽 → 趨勢

- **WHEN** the 總覽 group is active and the user clicks the 趨勢 sub-tab
- **THEN** the 趨勢 sub-tab becomes active and the 趨勢 page (the 資產趨勢 line-chart card) is shown

#### Scenario: Switch to the 定期 group

- **WHEN** the user clicks the 定期 group button
- **THEN** the 定期 group becomes active, its sub-tabs 總覽 and 記錄 replace the previous sub-tabs, and the 定期 → 總覽 page (upcoming deposits and rollups) is shown

#### Scenario: Switch to the MPF group

- **WHEN** the user clicks the MPF group button
- **THEN** the MPF group becomes active, its sub-tabs 總覽 and 記錄 replace the previous sub-tabs, and the MPF → 總覽 page (account totals and balances) is shown

#### Scenario: Open MPF → 記錄

- **WHEN** the MPF group is active and the user clicks the 記錄 sub-tab
- **THEN** the 記錄 sub-tab becomes active and the MPF history page (history rows filtered by year and account) is shown

#### Scenario: Switch to the 債券 group

- **WHEN** the user clicks the 債券 group button
- **THEN** the 債券 group becomes active, its 總覽 sub-tab replaces the previous sub-tabs, and the 債券 → 總覽 page (active bonds, coupon schedules, and matured history) is shown

#### Scenario: Switch to the AIA group

- **WHEN** the user clicks the AIA group button
- **THEN** the AIA group becomes active, its 總覽 sub-tab replaces the previous sub-tabs, and the AIA → 總覽 page (policy table and USD/HKD totals) is shown

#### Scenario: Switch to the 家人 group

- **WHEN** the user clicks the 家人 group button
- **THEN** the 家人 group becomes active, its 定期 sub-tab replaces the previous sub-tabs, and the 家人 → 定期 page (per-holder family deposits, notes, and history) is shown

#### Scenario: Switch to the 設定 group

- **WHEN** the user clicks the 設定 group button
- **THEN** the 設定 group becomes active, its 設定 sub-tab replaces the previous sub-tabs, and the 設定 page (活期帳戶 and 資產 tables plus the parameter sections) is shown

#### Scenario: Only active group's sub-tabs shown

- **WHEN** the 股票 group is active
- **THEN** the 總覽, 定期, MPF, 債券, AIA, 家人, and 設定 groups' sub-tabs are not shown in the nav

#### Scenario: No 月結 or 年結 group button

- **WHEN** the app loads
- **THEN** the first-level nav contains no 月結 and no 年結 button; those pages are reachable only as sub-tabs of 總覽

### Requirement: Sub-tab membership per group

The second level SHALL show the sub-tabs of the currently active group only — 總覽 SHALL contain 總覽, 月結, 年結, HappyPool, 評估, 趨勢 (in that order); 股票 SHALL contain 總覽, 交易記錄, 派息, 管理 (in that order), followed by 轉入記錄 while the market is 美股; 定期 SHALL contain 總覽, 記錄 (in that order); MPF SHALL contain 總覽, 記錄 (in that order); 債券 SHALL contain 總覽; AIA SHALL contain 總覽; 家人 SHALL contain 定期; 設定 SHALL contain 設定.

#### Scenario: 總覽 sub-tabs

- **WHEN** the 總覽 group is active
- **THEN** the second level shows 總覽, 月結, 年結, HappyPool, 評估, 趨勢 in that order and no other group's tabs

#### Scenario: Switching groups

- **WHEN** the user activates the 股票 group with the 港股 market selected
- **THEN** the second level shows 總覽, 交易記錄, 派息, 管理 in that order and no other group's tabs

#### Scenario: 美股 adds 轉入記錄

- **WHEN** the 股票 group is active and the user selects 美股
- **THEN** the second level shows 總覽, 交易記錄, 派息, 管理, 轉入記錄 in that order

#### Scenario: MPF sub-tabs

- **WHEN** the MPF group is active
- **THEN** the second level shows 總覽, 記錄 in that order and no other group's tabs

### Requirement: Default page is 總覽 → 總覽

The app SHALL open on the 總覽 group's 總覽 page (the headline totals, asset table, 半流動資金, and IBKR block).

#### Scenario: Initial landing page

- **WHEN** the app loads with no prior navigation
- **THEN** the 總覽 page is displayed, the 總覽 group button is marked active, and 總覽 is marked as the active sub-tab

### Requirement: Group selection opens the group's first sub-tab

Clicking a group button SHALL switch to that group and open its first sub-tab. The app SHALL NOT remember a previously visited sub-tab within a group.

#### Scenario: Return to a group

- **WHEN** the user is on 股票 → 管理, clicks 定期, then clicks 股票 again
- **THEN** the 股票 → 總覽 page is shown, not 管理

#### Scenario: Return to 總覽 after visiting 年結

- **WHEN** the user is on 總覽 → 年結, clicks 定期, then clicks 總覽 again
- **THEN** the 總覽 → 總覽 page is shown, not 年結

### Requirement: Market toggle is hidden outside the 股票 group

The 港股/美股 market toggle SHALL be shown while the 股票 group is active and SHALL control the market for all of its sub-pages (總覽, 交易記錄, 派息, 管理, and the 美股-only 轉入記錄). It SHALL be hidden while the 總覽 (including its 月結 and 年結 sub-tabs), 定期, MPF, 債券, AIA, 家人, or 設定 group is active. The selected market SHALL persist when switching between stock sub-tabs. Switching to 港股 while 轉入記錄 is open SHALL open 股票 → 總覽.

#### Scenario: Market toggle on stock pages

- **WHEN** the 股票 group is active on any of its sub-tabs
- **THEN** the 港股/美股 toggle is shown and switching it changes the market of the displayed page

#### Scenario: Market toggle hidden for 總覽

- **WHEN** the user switches to the 總覽 group
- **THEN** the 港股/美股 toggle is not shown

#### Scenario: Market toggle hidden for 總覽 → 月結

- **WHEN** the user opens the 月結 sub-tab of 總覽
- **THEN** the 港股/美股 toggle is not shown

#### Scenario: Market toggle hidden for 總覽 → 年結

- **WHEN** the user opens the 年結 sub-tab of 總覽
- **THEN** the 港股/美股 toggle is not shown

#### Scenario: Market toggle hidden for 定期

- **WHEN** the user switches to the 定期 group
- **THEN** the 港股/美股 toggle is not shown

#### Scenario: Market toggle hidden for MPF

- **WHEN** the user switches to the MPF group
- **THEN** the 港股/美股 toggle is not shown

#### Scenario: Market toggle hidden for 債券

- **WHEN** the user switches to the 債券 group
- **THEN** the 港股/美股 toggle is not shown

#### Scenario: Market toggle hidden for AIA

- **WHEN** the user switches to the AIA group
- **THEN** the 港股/美股 toggle is not shown

#### Scenario: Market toggle hidden for 家人

- **WHEN** the user switches to the 家人 group
- **THEN** the 港股/美股 toggle is not shown

#### Scenario: Market toggle hidden for 設定

- **WHEN** the user switches to the 設定 group
- **THEN** the 港股/美股 toggle is not shown

#### Scenario: Market persists across stock sub-tabs

- **WHEN** the user selects 美股 on 總覽 and then opens 交易記錄
- **THEN** 交易記錄 shows US trades

#### Scenario: Switching to 港股 leaves 轉入記錄

- **WHEN** the user is on 股票 → 轉入記錄 and selects 港股
- **THEN** 股票 → 總覽 opens for 港股 and the 轉入記錄 tab is no longer shown

### Requirement: Export link in the 總覽 sub-tab row

The 總覽 group's sub-tab row SHALL show an `Export` link after the `趨勢` sub-tab. The link SHALL NOT be a selectable sub-tab and SHALL NOT become active; clicking it SHALL download the analysis export (`GET /api/export/analysis`) rather than navigate to a page.

#### Scenario: 總覽 group is active

- **WHEN** the 總覽 group is active
- **THEN** the sub-tab row shows 總覽, 月結, 年結, HappyPool, 評估, 趨勢 followed by an `Export` link, and the Export link is never marked active

#### Scenario: Download the export

- **WHEN** the user clicks the `Export` link
- **THEN** the browser downloads `wealth-export-<as_of_date>.json` and the current page and active sub-tab do not change

#### Scenario: Export link only under 總覽

- **WHEN** any group other than 總覽 is active
- **THEN** no `Export` link is shown in its sub-tab row

### Requirement: 更新現價 action in the 股票 nav row

The 股票 group's second-level nav SHALL show a `更新現價` action button immediately after the 管理 sub-tab (before 轉入記錄 when the market is 美股). It is an action, not a sub-tab: clicking it SHALL NOT change the active sub-tab. Clicking it SHALL start a price fetch for the currently selected market, display a blocking overlay that prevents all other interaction until the fetch completes, then show the fetch outcome inline and refresh the displayed data.

#### Scenario: Button placement for 港股

- **WHEN** the 股票 group is active with the 港股 market selected
- **THEN** the second-level row shows 總覽, 交易記錄, 派息, 管理, then the 更新現價 button, in that order

#### Scenario: Button placement for 美股

- **WHEN** the 股票 group is active with the 美股 market selected
- **THEN** the second-level row shows 總覽, 交易記錄, 派息, 管理, 更新現價, 轉入記錄 in that order

#### Scenario: Clicking fetches for the selected market

- **WHEN** the user clicks 更新現價 while the 美股 market is selected
- **THEN** a blocking overlay is shown, a price fetch runs for market US only, and when it completes the overlay is dismissed, the outcome is displayed, and the page shows the refreshed prices

### Requirement: Destructive actions confirm through an in-app dialog

When a mutation runner call passes `confirm` text, the app SHALL show an in-app modal dialog carrying that text with 取消 and 確定 buttons. The dialog SHALL open with focus on 取消. Esc, 取消, and a click on the dialog backdrop SHALL each cancel: the action is not run and it is not an error. 確定 SHALL run the action. The native `window.confirm` SHALL NOT be used.

#### Scenario: Confirm declined

- **WHEN** the user triggers a destructive action and then presses Esc, clicks 取消, or clicks the backdrop
- **THEN** the dialog closes, no mutation runs, and no error is shown

#### Scenario: Confirm accepted

- **WHEN** the user triggers a destructive action and activates 確定
- **THEN** the dialog closes and the mutation runs

### Requirement: Mutation results announced to assistive technology

The app SHALL mount shared, visually hidden `role="status"` and `role="alert"` live regions. A successful `run` with a success message SHALL be announced in the polite region; a failed `run` or `reload` SHALL be announced in the assertive region; the 更新現價 outcome SHALL be announced. Announcements SHALL replace the region text so a repeated message is announced again, and clear themselves after a few seconds. The visible per-page success/error messages SHALL remain unchanged.

#### Scenario: Successful save

- **WHEN** a mutation completes with a success message
- **THEN** the message is placed in the `role="status"` region while the visible `<p class="ok">` is also shown

#### Scenario: Failed action

- **WHEN** a mutation or reload fails
- **THEN** the error message is placed in the `role="alert"` region while the visible error is also shown

### Requirement: Row action menus are keyboard operable and never clipped

Each row's ⋯ action menu SHALL open by click or keyboard and SHALL present its items as a menu to assistive technology. ArrowUp/ArrowDown SHALL move between items with wrapping, Home/End SHALL jump to the first/last item, and Esc or picking an item SHALL return focus to the ⋯ trigger. The menu SHALL render in the top layer and flip to stay inside the viewport — it SHALL NOT be clipped by table or card overflow.

#### Scenario: Keyboard open and navigate

- **WHEN** the user presses Enter, Space, or ArrowDown on a ⋯ trigger
- **THEN** the menu opens with focus on its first item, and ArrowDown/ArrowUp/Home/End move focus between the items

#### Scenario: Escape returns focus

- **WHEN** the user presses Esc inside an open menu
- **THEN** the menu closes and focus returns to the ⋯ trigger

### Requirement: Price-fetch overlay makes the page inert

While the 更新現價 blocking overlay is shown, the page's `header` and `main` SHALL be inert so neither pointer nor keyboard can reach their controls, and the overlay SHALL expose `role="status"`. When the fetch completes the page SHALL become interactive again.

#### Scenario: Overlay shown

- **WHEN** a price fetch is in progress
- **THEN** Tab cannot reach nav or page controls and the overlay announces itself as a status

#### Scenario: Overlay dismissed

- **WHEN** the price fetch completes
- **THEN** the overlay is removed and all controls are interactive again
