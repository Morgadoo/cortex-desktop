## REMOVED Requirements

### Requirement: Every step can be skipped and undone
**Reason**: Two ways to skip (a per-step Skip and "Skip setup") confused people (UX audit M6).
**Migration**: None. Replaced by "The welcome has one way to skip".

## ADDED Requirements

### Requirement: The welcome has one way to skip
The welcome SHALL offer one skip, "Skip setup", which ends it at once; the steps SHALL have no Skip of their own. Back and Escape SHALL go to the previous step, and Escape on the first step SHALL end it like "Skip setup". Skipping the whole welcome SHALL count as finishing it.

#### Scenario: Skip setup
- **WHEN** the user presses "Skip setup" on any step
- **THEN** the welcome closes and does not open again at the next start

#### Scenario: No per-step skip
- **WHEN** the service step shows
- **THEN** its foot has Back and one main button, and no Skip

#### Scenario: Escape
- **WHEN** the user presses Escape on step 3
- **THEN** step 2 shows

### Requirement: The service step chooses nothing and says where data goes
The service step SHALL open with no place and no provider chosen, SHALL list "On this computer" first with a line saying that what the person writes never leaves the computer, and SHALL, once a service on the internet is chosen, say in one sentence that what the person writes and the files they share are sent to that service, naming it. With nothing chosen its main button SHALL be "Continue", which moves on without saving.

#### Scenario: Opening the service step
- **WHEN** the service step shows on a fresh profile
- **THEN** neither choice is selected, "On this computer" is first, and the main button is "Continue"

#### Scenario: Choosing a service
- **WHEN** the user chooses "A service on the internet" and then Anthropic
- **THEN** the step says "What you write, and the files you share, are sent to Anthropic."

## MODIFIED Requirements

### Requirement: A pasted key is checked before it is saved
In the service step, the app SHALL check a pasted key with the chosen provider's token-free credential check before saving it, SHALL save the key and enable the provider only when the provider accepts it, and SHALL otherwise show a message that says whether the key was refused, the service could not be reached, or the service failed, together with where to get a key. The welcome SHALL offer only providers whose key can be checked this way, and SHALL ask for a service before checking.

#### Scenario: A refused key
- **WHEN** the user pastes a key the provider answers with 401 or 403
- **THEN** the message says the service refused the key, nothing is saved, and the step stays open

#### Scenario: A valid key
- **WHEN** the provider accepts the key
- **THEN** the key is saved to the keychain, the provider is enabled, the models reload and the next step shows

#### Scenario: No key
- **WHEN** the user presses "Check and continue" with the field empty
- **THEN** the message asks for the key and no request is sent

#### Scenario: On this computer
- **WHEN** the user chooses "On this computer"
- **THEN** the local profiles this computer can run are shown with their Download, the full download list only with advanced options on, and no key is asked
