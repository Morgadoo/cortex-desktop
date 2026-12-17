## MODIFIED Requirements

### Requirement: Attribution to the original project is kept

The licence and the credit that Cortex Desktop began as a fork of Proton's Lumo Desktop SHALL stay in the repository; removing the former identity from code SHALL NOT remove attribution. Every package SHALL ship `LICENSE` and `NOTICE`.

#### Scenario: Searching the code for the former name

- **WHEN** someone searches the repository for "lumo", ignoring case
- **THEN** it is found only in documentation, including the README credit and NOTICE, and in the attribution itself (the About screen's notices, their translations and their tests), and not in other code, configuration or tests

#### Scenario: A package carries the licence and the notice

- **WHEN** the app is packaged for any platform, or as a Flatpak
- **THEN** the package contains `LICENSE` and `NOTICE`

## ADDED Requirements

### Requirement: NOTICE records the modification

A top-level `NOTICE` SHALL say that Cortex Desktop is a modified version of Lumo Desktop by Proton AG, give the upstream repository and licence, the date modifications began, that the git history lists every change, and where the source is. It SHALL say that Cortex is not affiliated with or endorsed by Proton AG.

#### Scenario: Reading NOTICE

- **WHEN** someone opens `NOTICE`
- **THEN** it names Lumo Desktop by Proton AG, `https://github.com/ProtonLumo/lumo-desktop`, GPL-3.0, 2026-11-17, the git history and `https://github.com/Morgadoo/cortex-desktop`

### Requirement: About shows the legal notices

About Cortex SHALL show the version, a copyright line, that the program comes with absolutely no warranty, that it is free software under the GNU General Public License version 3 with a way to read the licence in the app without a network, the credit "Based on Lumo Desktop by Proton AG", and a link to the source. About SHALL open from the app menu, the account menu's licence line and the tray.

#### Scenario: Opening About from the app menu

- **WHEN** the user chooses About Cortex in the app menu
- **THEN** a dialog shows the version, the copyright line, "This program comes with ABSOLUTELY NO WARRANTY.", the GPL-3.0 statement, the credit to Lumo Desktop and buttons to read the licence and open the source

#### Scenario: Reading the licence offline

- **WHEN** the user chooses "Read the licence" with no network
- **THEN** the full GPL-3.0 text appears in the dialog

#### Scenario: About in Portuguese

- **WHEN** the interface language is Portuguese and About is open
- **THEN** the credit reads "Baseado no Lumo Desktop, da Proton AG."
