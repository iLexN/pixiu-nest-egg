# Spec Delta

## ADDED Requirements

### Requirement: Copying over plain-HTTP LAN access
The trade-history 複製 action SHALL copy the trade summary to the clipboard in current Chrome when the UI is accessed through a plain-HTTP LAN address.

#### Scenario: Copying a trade over LAN HTTP
- **WHEN** the user opens the UI at a plain-HTTP LAN address in current Chrome and chooses 複製 on a trade
- **THEN** the clipboard holds that trade's four-line summary and the row briefly shows that the trade was copied
