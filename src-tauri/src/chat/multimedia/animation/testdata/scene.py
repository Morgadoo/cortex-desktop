import os
import socket

import manimgx as m


def reached():
    # ManimGX can live under the home folder, which then exists with only the way to it inside.
    home = r"{home}"
    names = os.listdir(home) if os.path.isdir(home) else []
    found = [name for name in names if os.path.isfile(os.path.join(home, name))]
    for path in (home + "/.ssh", home + "/.config", r"{app}/chat/providers.json"):
        if os.path.exists(path):
            found.append(path)
    for host in ("127.0.0.1", "192.0.2.1", "example.com"):
        try:
            socket.create_connection((host, 80), timeout=2).close()
            found.append(host)
        except ConnectionRefusedError:
            # Loopback is the sandbox's own: nothing listens there.
            assert host == "127.0.0.1", host
        except OSError:
            pass
    return found


assert not reached(), f"reached {reached()}"


class Main(m.Scene):
    def construct(self):
        self.play(m.Create(m.Circle()), run_time=0.5)
        self.play(m.Write(m.Text("Cortex")), run_time=0.5)
        self.wait(0.2)
