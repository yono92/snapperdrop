"""Synthetic GTK3 controls for the private Xvfb recording test only."""
import ctypes as c
import os
assert os.environ.get("SNAPPERDROP_XVFB") == "isolated"
assert os.environ["DISPLAY"].startswith(":") and int(os.environ["DISPLAY"][1:]) >= 100
gtk = c.CDLL("libgtk-3.so.0")
p = c.c_void_p
n = c.c_int
s = c.c_char_p


def call(name, result, types, *args):
    fn = getattr(gtk, "gtk_" + name)
    fn.restype = result
    fn.argtypes = types
    return fn(*args)


call("init", None, [p, p], None, None)
window = call("window_new", p, [n], 0)
call("window_set_title", None, [p, s], window, b"SnapperInputFixture")
call("window_set_default_size", None, [p, n, n], window, 480, 270)
box = call("box_new", p, [n, n], 1, 0)
call("container_add", None, [p, p], window, box)
button = call("button_new_with_label", p, [s], b"Non-editing control")
plain = call("entry_new", p, [])
password = call("entry_new", p, [])
call("entry_set_visibility", None, [p, n], password, 0)
for control in [button, plain, password]:
    call("box_pack_start", None, [p, p, n, n, n], box, control, 1, 1, 0)
call("widget_show_all", None, [p], window)
call("widget_grab_focus", None, [p], button)
call("main", None, [])
