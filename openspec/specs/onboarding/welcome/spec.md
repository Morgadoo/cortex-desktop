# onboarding/welcome Specification

## Purpose

Defines the first-run welcome: when it shows, its four steps, skipping and going back, what it stores, how a provider key is checked, and how to open it again.

## Requirements

### Requirement: The welcome shows only on a fresh profile
The app SHALL open the welcome at startup when it has never been finished or skipped and no provider is set up (ready, with a saved key, or enabled), or when it was interrupted by a reload it caused; otherwise it SHALL NOT open by itself.

#### Scenario: A new installation
- **WHEN** the app starts with no provider set up and the welcome never finished
- **THEN** the welcome opens at step 1

#### Scenario: An installation with a provider
- **WHEN** the app starts with a provider set up and the welcome never finished
- **THEN** the welcome does not open

#### Scenario: Finished or skipped
- **WHEN** the welcome was finished or skipped and the app starts with no provider set up
- **THEN** the welcome does not open

#### Scenario: Language changed during the welcome
- **WHEN** the language is changed in step 3 and the window reloads
- **THEN** the welcome reopens at step 4, even though a provider is now set up

### Requirement: Four steps in order
The welcome SHALL have four steps in this order: where you work (personal, work or study), connect a service, your profile (name and interface language), and "almost ready" with an "I'm a programmer" switch and a button to the first chat.

#### Scenario: Going forward
- **WHEN** the user continues from each step
- **THEN** the steps show in the order place, service, profile, ready, and continuing from ready finishes the welcome and opens a new chat with the message box focused

### Requirement: The welcome stores its choices
The welcome SHALL store the place chosen in step 1 (used only to choose the home screen's suggestions) and the "I'm a programmer" switch of step 4, on this device; the name SHALL be saved to the profile and the language to the interface language setting.

#### Scenario: Place changes suggestions
- **WHEN** the user picks Study in step 1
- **THEN** the home screen's first suggestion is about studying

#### Scenario: Programmer stored
- **WHEN** the user turns on "I'm a programmer" and starts the first chat
- **THEN** the stored programmer preference is on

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

### Requirement: The welcome is keyboard usable
The welcome SHALL move focus to the first control of each step, keep Tab within the dialog, let arrow keys move between the options of a choice, and let Enter in the key field run the check.

#### Scenario: Keyboard only
- **WHEN** the user completes the welcome with Tab, arrow keys, Space and Enter only
- **THEN** every step can be completed or skipped

### Requirement: The welcome can be opened again
Settings → Providers & models SHALL offer "Set up again", shown with "Mostrar opções avançadas" on, which closes Settings and opens the welcome at step 1.

#### Scenario: Reopen
- **WHEN** the user presses "Set up again"
- **THEN** the welcome opens at step 1, and finishing or skipping it leaves it closed at the next start

### Requirement: The welcome asks once about automatic update checks
The welcome's last step SHALL show, beside "I'm a programmer", a switch "Check for updates automatically?" that is off. Starting the first chat with it on SHALL turn automatic update checks on; leaving it off, skipping the step or skipping the welcome SHALL leave them off.

#### Scenario: Turned on
- **WHEN** the person turns the switch on and starts the first chat
- **THEN** automatic update checks are on

#### Scenario: Skipped
- **WHEN** the person presses "Skip setup"
- **THEN** automatic update checks stay off and no update check is made at the next start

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

### Requirement: Saving a checked key keeps the provider's address
When the welcome saves a key the provider accepted, it SHALL keep the address and the models already set for that provider, so the chats go where the key was checked.

#### Scenario: A service with its own address
- **WHEN** the provider already has an address set and the user connects it in the welcome
- **THEN** the key is checked at that address, the address stays saved, and the first chat is sent there

#### Scenario: A service with nothing set
- **WHEN** the provider has no address of its own
- **THEN** the key is saved with the provider's default address, as before

### Requirement: Guided local setup
Welcome SHALL show up to three fitting chat and speech choices before the full catalogue and offer explicit alternatives without a chat model.

#### Scenario: Empty setup
- **WHEN** a person finishes without a chat model
- **THEN** they can download a fitting recommendation when available, choose a provider or defer setup

#### Scenario: Browsing models
- **WHEN** the person expands the selection
- **THEN** all downloads remain available with offline fit and speed estimates for chat when hardware is known

### Requirement: Model and privacy visibility
Settings SHALL identify the selected model and provider and link to Private and a summary of remote services and payloads.

#### Scenario: Cloud provider configured
- **WHEN** Privacy opens
- **THEN** the provider and data it can receive appear alongside the Private control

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
