# Spec Delta

## ADDED Requirements

### Requirement: Error response shape completeness

The shared error response body SHALL always carry the `error`, `message`, and `fields` keys; `fields` SHALL be an empty array when there are no per-field errors. The generated OpenAPI document and the runtime responses SHALL agree on this shape.

#### Scenario: Validation error carries fields

- **WHEN** a request fails validation with per-field errors
- **THEN** the response body carries those errors in `fields`

#### Scenario: Non-field error carries an empty array

- **WHEN** a request fails with an error that has no per-field detail, such as a not-found or conflict
- **THEN** the response body still carries `fields` as an empty array
