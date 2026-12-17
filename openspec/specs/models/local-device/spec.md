# models/local-device Specification

## Purpose

Defines how Cortex learns what this computer can run: detecting its memory, graphics cards and processor, choosing the device for local models ("Automático" or a manual choice), the short startup test, and the screen "Este computador consegue correr".

## Requirements

### Requirement: Detection never fails
The app SHALL detect the total and free memory, each graphics card's maker, name, kind, memory and driver, and the processor's name, threads and features, from the sources the operating system offers, and SHALL show a value no source could give as "não detetado" instead of failing. Detection SHALL NOT run at app start.

#### Scenario: A computer without the NVIDIA or Vulkan tools
- **WHEN** neither `nvidia-smi` nor `vulkaninfo` nor `llama-server` is present
- **THEN** the screen still shows the memory and processor, the cards the system lists, and "não detetado" for what is missing

#### Scenario: Parsing each source
- **WHEN** the output of `nvidia-smi`, `vulkaninfo --summary`, `llama-server --list-devices`, `/proc/meminfo`, `/proc/cpuinfo` or the drm folder captured on real computers is parsed
- **THEN** the names, memory sizes, kinds and drivers in it are read correctly

### Requirement: Automático follows the fallback chain
With "Automático", the device for local models SHALL be the first of: a dedicated NVIDIA card (CUDA when that build is present, else Vulkan), another dedicated card (Vulkan), Apple Silicon (Metal), an integrated card (Vulkan) only when the startup test measured it faster than the processor, and the processor, which is always available. The NPU SHALL never be chosen, and a device that failed to load SHALL be skipped until its driver changes.

#### Scenario: No graphics card
- **WHEN** the computer has no graphics card
- **THEN** "Automático" chooses the processor

#### Scenario: A dedicated card
- **WHEN** the computer has a dedicated card with 4, 8, 16 or 24 GB of memory
- **THEN** "Automático" chooses that card, with the processor after it in the chain

#### Scenario: An integrated card without a measured gain
- **WHEN** the only card is integrated and no test measured it faster than the processor
- **THEN** "Automático" chooses the processor

#### Scenario: A device that failed
- **WHEN** the first device of the chain failed to load in the test
- **THEN** the test moves to the next device and "Automático" no longer chooses the failed one

### Requirement: A manual device choice in advanced mode
The device SHALL be "Automático" by default; the setting to choose a device by hand SHALL show only with "Mostrar opções avançadas", and a chosen device that is no longer present SHALL fall back to "Automático". The built-in models SHALL run on the device chosen.

#### Scenario: Choosing the processor
- **WHEN** an advanced user chooses the processor
- **THEN** the next built-in model starts on the processor only

### Requirement: A short startup test, only when asked
The app SHALL measure how fast this computer runs the Rápido profile's local model, with a short request to the local server on this computer, only when the person asks or the first time "Privado" is turned on, and never at app start. The test SHALL send nothing off the computer, SHALL refuse a server address that is not this computer, and SHALL store the result with the device and driver it ran on.

#### Scenario: Measuring speed
- **WHEN** the person runs the test and the local server answers 64 tokens
- **THEN** the tokens per second are stored and the profiles are judged from them

#### Scenario: First use of Privado
- **WHEN** the person turns on "Privado" for the first time and no test is stored
- **THEN** the test runs in the background once

#### Scenario: A chat is answering
- **WHEN** the test is asked for while a chat answers with another built-in model
- **THEN** the test does not take the graphics card from it and says to try again when it finishes

#### Scenario: No local model
- **WHEN** the test is asked for and no local model is on the computer
- **THEN** nothing runs and the screen says to download a model first

### Requirement: The screen shows what each profile can run
Settings → Modelo SHALL show, at the basic level, "Este computador consegue correr": for Rápido, Equilibrado and Inteligente, the model judged and ✓ (15 tokens per second or more), "✓ (mais lento)" (5 to 15), or "Não disponível neste computador" (below 5, or not enough memory), with the memory needed and that with Privado off the profile uses the cloud; where models run ("Automático" and the device); and what was detected.

#### Scenario: Inteligente without a graphics card
- **WHEN** the computer has 16 GB of memory and no graphics card
- **THEN** Inteligente shows "Não disponível neste computador" and says it uses the cloud with Privado off

#### Scenario: Before any test
- **WHEN** no test has run
- **THEN** each profile that fits in memory shows that it should run, and the screen offers the test
