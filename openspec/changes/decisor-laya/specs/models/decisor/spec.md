## ADDED Requirements

### Requirement: The local tier can use a native decision model
When Laya is downloaded and "Modelo do Decisor" is Laya, the local tier SHALL answer through `/v1/systemone` on Laya's own `llama-server` on the processor, reading each option's probability by its name. A decision SHALL never wait for that server to start: until it is ready, the generative reader on the served chat model SHALL answer. A reply without every option SHALL give no answer.

#### Scenario: Laya answers
- **WHEN** the setting is Laya, Laya's server is ready and a question is asked
- **THEN** the local tier sends one `choice` question to `/v1/systemone` and returns its probabilities in the question's option order, with tier local

#### Scenario: Laya is not ready yet
- **WHEN** the setting is Laya and Laya is downloaded but its server has not started
- **THEN** the server is started in the background, and this decision uses the served chat model's generative reader, or no local answer if none is served

#### Scenario: Laya is not downloaded
- **WHEN** the setting is Laya and the model is not on this computer
- **THEN** nothing is downloaded or started, and the generative reader is used

### Requirement: The person chooses the Decisor's local model
An advanced setting "Modelo do Decisor", kept per computer, SHALL offer the local chat model (default, the generative reader, which was right more often on the measured test set), Laya (faster, less accurate) and off. The generative choice SHALL use only the generative reader; off SHALL skip the local tier, leaving the heuristics and, where the caller allows it, the cloud tier.

#### Scenario: Off
- **WHEN** the setting is off
- **THEN** no local model is asked, and decisions come from the heuristics or the cloud tier

#### Scenario: Default
- **WHEN** nothing was chosen and Laya's server could run
- **THEN** Laya is not started and the served chat model answers through the grammar reader

### Requirement: The local tier never leaves this computer
The local tier SHALL send requests only to a loopback address (`127.0.0.0/8`, `::1` or `localhost`) and SHALL refuse any other endpoint before sending anything, whatever the setting. With Privado on, a decision SHALL therefore reach no cloud service through the local tier, and the router's Decisors SHALL have no cloud tier.

#### Scenario: A remote endpoint
- **WHEN** the local tier is given an endpoint on another host
- **THEN** no request is sent to it and the tier gives no answer

#### Scenario: Privado on
- **WHEN** Privado is on and a message is routed
- **THEN** the local tier asks only a server on 127.0.0.1, and no cloud tier is built
