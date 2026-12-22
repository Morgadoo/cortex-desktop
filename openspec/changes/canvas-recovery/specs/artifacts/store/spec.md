# Spec Delta

## ADDED Requirements

### Requirement: A repaired keychain unlocks the store without a restart
When the key could not be read at start, the app SHALL try again on each explicit send or provider save, one attempt at a time per profile, and SHALL NOT change the encryption switch.

#### Scenario: The default keychain appears
- **WHEN** the app started without a default keychain, the person creates one and sends a message
- **THEN** one key is kept in it and artifacts can be saved, with the encryption switch as it was

#### Scenario: No keychain at all
- **WHEN** the switch is off and the keychain stays unavailable
- **THEN** a local chat is answered and a provider without a key can be saved

### Requirement: Trying again never weakens the lock
A retry SHALL make a key only when no saved data needs the original one, SHALL check the key against the saved data before using it, and SHALL write nothing in the clear to the store. A key that does not open the saved data SHALL block every write to the profile.

#### Scenario: The keychain has no key for sealed data
- **WHEN** saved data needs a key that the keychain does not have
- **THEN** no key is created, the store stays locked and the sealed files are unchanged

#### Scenario: The keychain has another key
- **WHEN** the key in the keychain does not open the saved data
- **THEN** it is not used, writes are blocked and the sealed files are unchanged

#### Scenario: Another chat saves during the retry
- **WHEN** ordinary writes were allowed and the keychain is being tried again
- **THEN** another chat's reply is still saved
