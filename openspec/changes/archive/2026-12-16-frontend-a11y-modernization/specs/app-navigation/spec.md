# Spec Delta

## ADDED Requirements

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
