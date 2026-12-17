#!/usr/bin/python3
# The agent machine's only way out (roadmap R6.12, copied into the image by Containerfile).
#
# The machine runs with `--network none`: it has a loopback and nothing else, so nothing in it
# can reach the internet, the local network or the host by itself. Programs in the machine are
# told to use an HTTP proxy at 127.0.0.1:3128 (Chromium's --proxy-server, http_proxy and
# https_proxy). This relay owns that port and a Unix socket in /run/cortex-net, a folder the
# app mounts. The app keeps a few connections open to that socket; each program connection that
# arrives here is joined, byte for byte, to one of them. The app is the proxy: it reads the
# request, checks the host against the agent's approved domains, resolves it and connects. This
# relay decides nothing and sees nothing but bytes.
#
# Why the app connects in, rather than the relay out: SELinux keeps a container from connecting
# to a socket owned by a process outside it, and turning SELinux off for the machine would
# weaken it. The app may connect to a socket the container owns.
import asyncio
import os

SOCKET = "/run/cortex-net/pool.sock"
PORT = 3128
# How long a program's connection waits for one of the app's connections before it is closed.
WAIT = 10

idle: "asyncio.Queue[tuple[asyncio.StreamReader, asyncio.StreamWriter]]" = asyncio.Queue()


async def from_app(reader, writer):
    await idle.put((reader, writer))


async def copy(reader, writer):
    try:
        while data := await reader.read(65536):
            writer.write(data)
            await writer.drain()
        if writer.can_write_eof():
            writer.write_eof()
    except (ConnectionError, OSError):
        pass


async def waiting_app():
    """The next of the app's connections that is still open. One the app closed while it waited
    here (the app quit or restarted) is dropped, not handed to a program."""
    while True:
        app_reader, app_writer = await idle.get()
        if app_reader.at_eof() or app_writer.is_closing():
            app_writer.close()
            continue
        return app_reader, app_writer


async def from_program(reader, writer):
    try:
        app_reader, app_writer = await asyncio.wait_for(waiting_app(), WAIT)
    except asyncio.TimeoutError:
        writer.close()
        return
    await asyncio.gather(copy(reader, app_writer), copy(app_reader, writer))
    for w in (writer, app_writer):
        try:
            w.close()
        except OSError:
            pass


async def main():
    try:
        os.unlink(SOCKET)
    except FileNotFoundError:
        pass
    app = await asyncio.start_unix_server(from_app, SOCKET)
    programs = await asyncio.start_server(from_program, "127.0.0.1", PORT)
    async with app, programs:
        await asyncio.gather(app.serve_forever(), programs.serve_forever())


asyncio.run(main())
