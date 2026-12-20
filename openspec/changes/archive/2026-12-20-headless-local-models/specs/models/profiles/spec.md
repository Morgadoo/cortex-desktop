## ADDED Requirements

### Requirement: Built-in models work before window setup
The app SHALL register the window's local model folder before dispatching command-line modes and SHALL keep Privado in force without a window.

#### Scenario: An installed model answers a private prompt
- **GIVEN** Privado is on and a built-in chat model is installed
- **WHEN** the person runs `cortex-desktop -p "Hello" --model local/<id>` for that model
- **THEN** the built-in model answers on standard output without a window or a cloud provider
- **AND** the command exits successfully
