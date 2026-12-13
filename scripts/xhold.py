#!/usr/bin/env python3
# Удержание клавиши: xhold.py <display> <keysym_hex> <seconds> (ctypes, без python-xlib)
import ctypes, sys, time
X11 = ctypes.CDLL('libX11.so.6'); XT = ctypes.CDLL('libXtst.so.6')
X11.XOpenDisplay.restype = ctypes.c_void_p
X11.XKeysymToKeycode.restype = ctypes.c_uint
disp = X11.XOpenDisplay(sys.argv[1].encode())
code = X11.XKeysymToKeycode(disp, int(sys.argv[2], 0))
XT.XTestFakeKeyEvent(disp, code, 1, 0); X11.XFlush(disp)
time.sleep(float(sys.argv[3]))
XT.XTestFakeKeyEvent(disp, code, 0, 0); X11.XFlush(disp)
X11.XCloseDisplay(disp); print("HOLD OK")
