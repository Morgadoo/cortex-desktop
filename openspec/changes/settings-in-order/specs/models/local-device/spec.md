## MODIFIED Requirements

### Requirement: The screen shows what each profile can run
Settings → Model SHALL show, at the basic level, the local model of Rápido, Equilibrado and Inteligente with one verdict in words: it answers fast (15 tokens per second or more), it is slow on this computer, or it is not available here, with the memory it needs and that with Privado off the profile uses the cloud. Tokens per second SHALL show only with advanced options. Where models run and what was detected SHALL be one click away.

#### Scenario: Inteligente without a graphics card
- **WHEN** the computer has 16 GB of memory and no graphics card
- **THEN** Inteligente shows "Não disponível neste computador" and says it uses the cloud with Privado off

#### Scenario: Before any test
- **WHEN** no test has run
- **THEN** each profile that fits in memory shows an estimated verdict, the list says it is an estimate, and it offers the test

## ADDED Requirements

### Requirement: One judge for every list of local models
Every place that says how a local model does on this computer SHALL use the same judgement and the same download size. It SHALL use the measured speed when the short test ran on the device in use, and an estimate otherwise. A model SHALL be called too slow to use only from a measurement. The window SHALL say whether the speeds were measured or estimated.

#### Scenario: The profile and the catalogue
- **WHEN** a model is a profile's and is also in the catalogue
- **THEN** both give it the same verdict and the same speed

#### Scenario: A low estimate
- **WHEN** no test has run and the estimate for a model that fits is 3 tokens per second
- **THEN** it is shown as slow on this computer, and the profile keeps using it

#### Scenario: A low measurement
- **WHEN** the test shows a model would answer at less than 5 tokens per second
- **THEN** it is shown as too slow here
