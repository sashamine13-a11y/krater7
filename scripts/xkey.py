#!/usr/bin/env python3
# XTEST-нажатия: xkey.py <display> <key>...
import sys, time
from Xlib import display, X, XK
from Xlib.ext import xtest
d = display.Display(sys.argv[1])
for k in sys.argv[2:]:
    code = d.keysym_to_keycode(XK.string_to_keysym(k))
    if not code: continue
    xtest.fake_input(d, X.KeyPress, code); d.sync(); time.sleep(0.05)
    xtest.fake_input(d, X.KeyRelease, code); d.sync(); time.sleep(0.12)
d.close()
print("sent:", sys.argv[2:])
