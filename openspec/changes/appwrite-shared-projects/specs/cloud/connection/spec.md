# Spec Delta

## Purpose

Let a person connect Cortex to an Appwrite they choose, and keep the app complete for everyone who does not.

## ADDED Requirements

### Requirement: Cortex works fully without an account
Everything that does not involve another person SHALL work without an account. With no connection set up, the app SHALL make no request to any Appwrite and SHALL NOT ask the person to create an account.

#### Scenario: A new profile
- **WHEN** a person uses chats, projects, notes, tasks and agents without setting up sharing
- **THEN** everything works and no request goes to an Appwrite

#### Scenario: Signing out
- **WHEN** a person signs out
- **THEN** their projects, notes and tasks stay on the computer and work as before

### Requirement: The person chooses the server
The app SHALL ship with no Appwrite address, project ID or API key. The person SHALL give the address and project ID by typing them or with an invitation code, and SHALL see the address and agree before the first request to it. The app SHALL accept only `https` or a server on this computer, and SHALL NOT follow redirects.

#### Scenario: A self-hosted Appwrite
- **WHEN** the person enters the address and project ID of their own Appwrite, prepared with the schema
- **THEN** signing in and sharing work as they do with Appwrite Cloud

#### Scenario: An address without encryption
- **WHEN** the person enters an `http` address that is not this computer
- **THEN** the app refuses it, says why and sends nothing

#### Scenario: A project that is not prepared
- **WHEN** the Appwrite project has no schema, or a newer one than the app knows
- **THEN** the app says which of the two it is and shares nothing

### Requirement: Signing in uses a code sent by email
The person SHALL sign in with a code sent to their email, with no password. The session SHALL be kept only in the credential store, and SHALL NOT reach the window, a log, an error message or an export.

#### Scenario: Signing in
- **WHEN** the person enters their email and then the code they received
- **THEN** Ligações shows the address they are signed in with

#### Scenario: No credential store
- **WHEN** the credential store cannot be used
- **THEN** the app says so and does not sign in

### Requirement: The person can end every session
The app SHALL offer to sign out on this computer and to sign out everywhere. When a session has ended, the app SHALL ask the person to sign in again and SHALL keep what is waiting to be sent.

#### Scenario: A lost computer
- **WHEN** the person chooses to sign out everywhere
- **THEN** the sessions on their other computers no longer work

#### Scenario: A session that expired
- **WHEN** the session ends while changes are waiting
- **THEN** the changes stay on the computer and are sent after the person signs in again
