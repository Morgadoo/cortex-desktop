# Proposal: keys-stay-with-their-server

## Why

A saved key or password is given for one service. The app should send it there and nowhere else,
and should start no program that the person has not seen. Roadmap phase R13 (reliability), from the
review before the first version.

## What Changes

- The Email connector asks for the password again when the server, the port, the encryption or the
  username changes, instead of trying the saved one there.
- The key of an OpenAPI tool server is given after the person sees the address that the
  description names, and stays with that address: a refresh that moves the server is refused.
- A key found in the environment is used only at the service's own address, not at a custom one.
- The tool servers in an imported agent's file are added turned off. A window shows the whole
  command or address of each, with a switch. The imported agent does not bring access to vault
  secrets, to the network for its code, or to other agents.
- An imported agent gets none of the tools that are already here until the person gives them.
- A connector that is turned off is not started with the app nor by a call, and turning it off
  closes it.
- The email password is kept in the keychain together with the servers and the username it was given
  for, and is checked against them before each connection.
- A key goes only over HTTPS, or to this computer.

## Out of scope

Keys of MCP servers, which are already cleared when the address changes.
