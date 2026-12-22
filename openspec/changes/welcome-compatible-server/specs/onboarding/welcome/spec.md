# Spec Delta

## ADDED Requirements

### Requirement: Connect an OpenAI-compatible server in step two
The welcome SHALL offer an OpenAI-compatible server separately from OpenAI in the existing Service list without advanced options. It SHALL show the destination, require an explicit base URL and key, and let the person pick a verified model without leaving the wizard. It SHALL keep local setup first and select nothing initially.

#### Scenario: New compatible service
- **WHEN** a person chooses the compatible server, enters a valid address and key, and requests a check
- **THEN** only that server receives the token-free model request, without redirects or fallback
- **AND** the person can select a returned model, confirm, finish the wizard and use that model at that same address for the first chat

#### Scenario: Unsafe or incomplete destination
- **WHEN** the address is absent, invalid, contains credentials, a query or a fragment, or uses plain HTTP off loopback, or the key is blank
- **THEN** the wizard explains what to correct without sending a request or saving credentials

#### Scenario: Service or storage failure
- **WHEN** the check is refused, blocked by privacy policy, redirected, unreachable, returns no usable model, or secure storage fails
- **THEN** the user stays in step two with actionable feedback and no false success, secret disclosure or retry against a different host

#### Scenario: Late result or changed destination
- **WHEN** the person leaves the step or changes the address, service or key before a check finishes
- **THEN** the old response cannot enable saving or advance setup, and a different destination cannot inherit the previous key

#### Scenario: Reopening with a configured address
- **WHEN** setup is reopened with an existing OpenAI-compatible address and custom models
- **THEN** the actual recipient is shown and an unchanged address retains its models
- **AND** replacing that destination requires a new key, successful check and explicit confirmation
