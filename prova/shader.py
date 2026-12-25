"""Compila e collega lo shader in Mesa, senza finestra né socket (EGL surfaceless).
Uso: python3 prova/shader.py. Richiede le librerie EGL/GL già usate dal desktop.
"""
import ctypes as c
import os
from pathlib import Path
import re

os.environ.setdefault("LIBGL_ALWAYS_SOFTWARE", "1")
egl = c.CDLL("libEGL.so.1")
ptr, integer, uint = c.c_void_p, c.c_int, c.c_uint


def bind(lib, name, result, *args):
    fn = getattr(lib, name)
    fn.restype, fn.argtypes = result, args
    return fn


platform = bind(egl, "eglGetPlatformDisplay", ptr, uint, ptr, c.POINTER(integer))
initialize = bind(egl, "eglInitialize", uint, ptr, c.POINTER(integer), c.POINTER(integer))
choose = bind(egl, "eglChooseConfig", uint, ptr, c.POINTER(integer), c.POINTER(ptr), integer, c.POINTER(integer))
api = bind(egl, "eglBindAPI", uint, uint)
context = bind(egl, "eglCreateContext", ptr, ptr, ptr, ptr, c.POINTER(integer))
current = bind(egl, "eglMakeCurrent", uint, ptr, ptr, ptr, ptr)
destroy = bind(egl, "eglDestroyContext", uint, ptr, ptr)
terminate = bind(egl, "eglTerminate", uint, ptr)
attrs = lambda *a: (integer * len(a))(*a)
display = platform(0x31DD, None, None)
assert display and initialize(display, None, None), "EGL surfaceless non disponibile"
root = Path(__file__).resolve().parent.parent
vertex = re.search(r'PIENO: &str = "(.*?)";', (root / "src/gfx.rs").read_text()).group(1)
fragment = (root / "src/scena.glsl").read_text()
cloud = (root / "src/nuvola.glsl").read_text()
stars = (root / "src/stelle.glsl").read_text()
light = re.search(r'LUCE: &str = "(.*?)";', (root / "src/gfx.rs").read_text(), re.S).group(1)
point = re.search(r'PUNTO: &str = "(.*?)";', (root / "src/gfx.rs").read_text(), re.S).group(1)
glass = (root / "src/vetro.rs").read_text()
common, slab, letters = ((root / f"src/{n}.glsl").read_text() for n in ("vetro", "lastra", "lettere"))
ink, stamp = (re.search(n + r': &str = "(.*?)";', glass, re.S).group(1) for n in ("INCHIOSTRO", "CALCO"))
try:
    for embedded, vertex, fragment in [(e, *p) for e in (False, True) for p in ((vertex, fragment), (cloud, point), (stars, light), (vertex, common + slab), (vertex, common + letters), (ink, stamp))]:
        assert api(0x30A0 if embedded else 0x30A2)
        config, count = ptr(), integer()
        assert choose(display, attrs(0x3033, 1, 0x3040, 0x40 if embedded else 8, 0x3038), c.byref(config), 1, c.byref(count)) and count.value
        version = attrs(0x3098, 3, 0x3038) if embedded else attrs(0x3098, 3, 0x30FB, 3, 0x30FD, 1, 0x3038)
        ctx = context(display, config, None, version)
        assert ctx and current(display, None, None, ctx), "contesto non disponibile"
        gl = c.CDLL("libGLESv2.so.2" if embedded else "libGL.so.1")
        create = bind(gl, "glCreateShader", uint, uint)
        source = bind(gl, "glShaderSource", None, uint, integer, c.POINTER(c.c_char_p), ptr)
        compile_shader = bind(gl, "glCompileShader", None, uint)
        status = bind(gl, "glGetShaderiv", None, uint, uint, c.POINTER(integer))
        log = bind(gl, "glGetShaderInfoLog", None, uint, integer, ptr, c.c_char_p)
        program = bind(gl, "glCreateProgram", uint)()
        attach = bind(gl, "glAttachShader", None, uint, uint)
        delete = bind(gl, "glDeleteShader", None, uint)
        header = "#version 300 es\nprecision highp float;\nprecision highp int;\n" if embedded else "#version 330 core\n"
        try:
            for kind, body in ((0x8B31, vertex), (0x8B30, fragment)):
                shader = create(kind)
                data = c.c_char_p((header + body).encode())
                source(shader, 1, c.byref(data), None)
                compile_shader(shader)
                ok, info = integer(), c.create_string_buffer(8192)
                status(shader, 0x8B81, c.byref(ok))
                log(shader, len(info), None, info)
                assert ok.value, info.value.decode()
                attach(program, shader)
                delete(shader)
            bind(gl, "glLinkProgram", None, uint)(program)
            bind(gl, "glGetProgramiv", None, uint, uint, c.POINTER(integer))(program, 0x8B82, c.byref(ok))
            bind(gl, "glGetProgramInfoLog", None, uint, integer, ptr, c.c_char_p)(program, len(info), None, info)
            assert ok.value, info.value.decode()
            print("ok ·", header.splitlines()[0], "· compilazione e link")
        finally:
            bind(gl, "glDeleteProgram", None, uint)(program)
            current(display, None, None, None)
            destroy(display, ctx)
finally:
    terminate(display)
