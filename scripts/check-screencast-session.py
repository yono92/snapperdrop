#!/usr/bin/env python3
"""Probe an active Linux ScreenCast portal. Never start capture or request sound."""

import secrets
import time

from gi.repository import Gio, GLib

DEST = "org.freedesktop.portal.Desktop"
OBJECT = "/org/freedesktop/portal/desktop"
API = "org.freedesktop.portal.ScreenCast"


def probe():
    bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
    replies = {}

    def response(_bus, _sender, path, _iface, _name, args, _data):
        replies[path] = args.unpack()

    def request(method, params):
        path, = bus.call_sync(DEST, OBJECT, API, method, params, None, 0, 5000, None).unpack()
        deadline = time.monotonic() + 8
        while path not in replies:
            if time.monotonic() > deadline:
                raise TimeoutError(f"{method} did not receive a portal response")
            GLib.MainContext.default().iteration(False)
            time.sleep(0.01)
        code, data = replies.pop(path)
        if code:
            raise RuntimeError(f"{method} failed with portal response {code}")
        print(f"{method} completed")
        return data

    def token():
        return GLib.Variant("s", "snapper" + secrets.token_hex(8))

    subscription = bus.signal_subscribe(
        DEST, "org.freedesktop.portal.Request", "Response", None, None, 0, response, None
    )
    try:
        options = {"handle_token": token(), "session_handle_token": token()}
        session = request("CreateSession", GLib.Variant("(a{sv})", (options,)))["session_handle"]
        try:
            # A single monitor is eligible. No Start or OpenPipeWireRemote call follows.
            options = {
                "handle_token": token(),
                "types": GLib.Variant("u", 1),
                "multiple": GLib.Variant("b", False),
            }
            request("SelectSources", GLib.Variant("(oa{sv})", (session, options)))
        finally:
            bus.call_sync(DEST, session, "org.freedesktop.portal.Session", "Close",
                          None, None, 0, 5000, None)
            print("Session closed before capture")
    finally:
        bus.signal_unsubscribe(subscription)


if __name__ == "__main__":
    probe()
