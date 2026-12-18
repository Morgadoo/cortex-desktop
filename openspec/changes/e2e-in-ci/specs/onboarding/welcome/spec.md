## ADDED Requirements

### Requirement: Saving a checked key keeps the provider's address
When the welcome saves a key the provider accepted, it SHALL keep the address and the models already set for that provider, so the chats go where the key was checked.

#### Scenario: A service with its own address
- **WHEN** the provider already has an address set and the user connects it in the welcome
- **THEN** the key is checked at that address, the address stays saved, and the first chat is sent there

#### Scenario: A service with nothing set
- **WHEN** the provider has no address of its own
- **THEN** the key is saved with the provider's default address, as before
