"""What WebDriver cannot do to a window under the virtual display: press its close button.
`driver.close()` takes the page away and leaves the window, so Cortex never hears of it."""
import ctypes
from ctypes import byref, c_char_p, c_int, c_long, c_uint, c_ulong, c_void_p


class _ClientMessage(ctypes.Structure):
    _fields_ = [("type", c_int), ("serial", c_ulong), ("send_event", c_int), ("display", c_void_p),
                ("window", c_ulong), ("message_type", c_ulong), ("format", c_int), ("data", c_long * 5)]


class _Event(ctypes.Union):
    _fields_ = [("client", _ClientMessage), ("pad", c_long * 24)]


def _open():
    x = ctypes.CDLL("libX11.so.6")
    x.XOpenDisplay.restype = c_void_p
    x.XDefaultRootWindow.restype = x.XInternAtom.restype = c_ulong
    x.XDefaultRootWindow.argtypes = x.XCloseDisplay.argtypes = [c_void_p]
    x.XInternAtom.argtypes = [c_void_p, c_char_p, c_int]
    x.XQueryTree.argtypes = [c_void_p, c_ulong, c_void_p, c_void_p, c_void_p, c_void_p]
    x.XFetchName.argtypes = [c_void_p, c_ulong, c_void_p]
    x.XSendEvent.argtypes = [c_void_p, c_ulong, c_int, c_long, c_void_p]
    x.XFree.argtypes = [c_void_p]
    display = x.XOpenDisplay(None)
    assert display, "no X display"
    return x, display


def windows():
    """The named top-level windows: {id: title}. Without those that a web view's process keeps for
    itself, 10 by 10 and never shown: the WebKit of an AppImage has one for each web view."""
    x, display = _open()
    root, parent, children, count = c_ulong(), c_ulong(), ctypes.POINTER(c_ulong)(), c_uint()
    x.XQueryTree(display, x.XDefaultRootWindow(display), byref(root), byref(parent), byref(children), byref(count))
    named = {}
    for child in children[: count.value]:
        name = c_char_p()
        if x.XFetchName(display, child, byref(name)) and name.value:
            title = name.value.decode(errors="replace")
            if title != "WebKitWebProcess":
                named[child] = title
            x.XFree(name)
    x.XCloseDisplay(display)
    return named


def press_close(window):
    """Asks `window` to close, as its close button does (WM_DELETE_WINDOW)."""
    x, display = _open()
    event = _Event()
    message = event.client
    message.type, message.window, message.format = 33, window, 32  # ClientMessage
    message.message_type = x.XInternAtom(display, b"WM_PROTOCOLS", 0)
    message.data[0] = x.XInternAtom(display, b"WM_DELETE_WINDOW", 0)
    x.XSendEvent(display, window, 0, 0, byref(event))
    x.XCloseDisplay(display)
