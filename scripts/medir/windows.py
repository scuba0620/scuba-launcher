# SPDX-License-Identifier: GPL-3.0-or-later
"""What measure-engine.py asks of Windows. It only looks, except for the Enter key and closing its own engine."""
import ctypes
import shutil
import struct
import subprocess
import time
from ctypes import wintypes

kernel = ctypes.WinDLL("kernel32", use_last_error=True)
user = ctypes.WinDLL("user32", use_last_error=True)
for f, result, args in (
    (kernel.OpenFileMappingW, wintypes.HANDLE, (wintypes.DWORD, wintypes.BOOL, wintypes.LPCWSTR)),
    (kernel.MapViewOfFile, ctypes.c_void_p, (wintypes.HANDLE, wintypes.DWORD, wintypes.DWORD, wintypes.DWORD, ctypes.c_size_t)),
    (kernel.UnmapViewOfFile, wintypes.BOOL, (ctypes.c_void_p,)),
    (kernel.CloseHandle, wintypes.BOOL, (wintypes.HANDLE,)),
    (kernel.OpenProcess, wintypes.HANDLE, (wintypes.DWORD, wintypes.BOOL, wintypes.DWORD)),
    (kernel.QueryFullProcessImageNameW, wintypes.BOOL, (wintypes.HANDLE, wintypes.DWORD, wintypes.LPWSTR, ctypes.POINTER(wintypes.DWORD))),
    (user.GetForegroundWindow, wintypes.HWND, ()),
    (user.SetForegroundWindow, wintypes.BOOL, (wintypes.HWND,)),
    (user.keybd_event, None, (wintypes.BYTE, wintypes.BYTE, wintypes.DWORD, ctypes.c_size_t)),
):
    f.restype, f.argtypes = result, args

NO_WINDOW = 0x08000000


def keep_awake(on=True):
    """While this program runs, Windows neither sleeps nor turns the screen off. Nothing is changed for good."""
    kernel.SetThreadExecutionState(0x80000003 if on else 0x80000000)


def free_ram_gb():
    class Status(ctypes.Structure):
        _fields_ = [("size", wintypes.DWORD), ("load", wintypes.DWORD)] + [(n, ctypes.c_uint64) for n in (
            "total", "free", "page", "page_free", "virtual", "virtual_free", "extended")]
    s = Status(size=ctypes.sizeof(Status))
    kernel.GlobalMemoryStatusEx(ctypes.byref(s))
    return s.free / 2 ** 30


def cpu_busy(seconds):
    """Per cent of the processor in use over the next `seconds`."""
    def read():
        t = [ctypes.c_uint64() for _ in range(3)]
        kernel.GetSystemTimes(*map(ctypes.byref, t))
        return [v.value for v in t]
    a = read()
    time.sleep(seconds)
    idle, kern, usr = (y - x for x, y in zip(a, read()))
    return 100 * (1 - idle / max(1, kern + usr))


def gpu():
    """(temperature, per cent in use, MB in use) of the NVIDIA card, or None."""
    tool = shutil.which("nvidia-smi")
    if not tool:
        return None
    try:
        r = subprocess.run([tool, "--query-gpu=temperature.gpu,utilization.gpu,memory.used", "--format=csv,noheader,nounits"],
                           capture_output=True, text=True, timeout=20, creationflags=NO_WINDOW)
        return tuple(float(v) for v in r.stdout.splitlines()[0].split(","))
    except (OSError, subprocess.TimeoutExpired, ValueError, IndexError):
        return None


def programs(names):
    """The processes with one of these file names: [(pid, name, path)]."""
    class Entry(ctypes.Structure):
        _fields_ = [("size", wintypes.DWORD), ("usage", wintypes.DWORD), ("pid", wintypes.DWORD), ("heap", ctypes.c_size_t),
                    ("module", wintypes.DWORD), ("threads", wintypes.DWORD), ("parent", wintypes.DWORD), ("base", wintypes.LONG),
                    ("flags", wintypes.DWORD), ("name", wintypes.WCHAR * 260)]
    kernel.CreateToolhelp32Snapshot.restype = wintypes.HANDLE
    shot = kernel.CreateToolhelp32Snapshot(2, 0)
    e, out = Entry(size=ctypes.sizeof(Entry)), []
    more = kernel.Process32FirstW(wintypes.HANDLE(shot), ctypes.byref(e))
    while more:
        if e.name.lower() in names:
            out.append((e.pid, e.name, program_path(e.pid)))
        more = kernel.Process32NextW(wintypes.HANDLE(shot), ctypes.byref(e))
    kernel.CloseHandle(shot)
    return out


def program_path(pid):
    handle = kernel.OpenProcess(0x1000, False, pid)
    if not handle:
        return ""
    text, size = ctypes.create_unicode_buffer(1024), wintypes.DWORD(1024)
    ok = kernel.QueryFullProcessImageNameW(handle, 0, text, ctypes.byref(size))
    kernel.CloseHandle(handle)
    return text.value if ok else ""


def end_tree(pid):
    """Ends a program that does not close, with what it started. Only ever called with an engine started here."""
    try:
        subprocess.run(["taskkill", "/PID", str(pid), "/T", "/F"], capture_output=True, creationflags=NO_WINDOW, timeout=60)
    except (OSError, subprocess.TimeoutExpired):
        pass


def to_front(hwnd):
    """Puts the window `hwnd` in front. Windows only lets a program do that when the last key came from it, or when
    nobody has touched the PC for a while: if it refuses, a press of Alt by us makes it so."""
    if not hwnd:
        return False
    for alt in (False, True):
        if user.GetForegroundWindow() == hwnd:
            return True
        if alt:
            user.keybd_event(0x12, 0x38, 0, 0)
        user.SetForegroundWindow(hwnd)
        if alt:
            user.keybd_event(0x12, 0x38, 2, 0)
        time.sleep(0.2)
    return user.GetForegroundWindow() == hwnd


def press_enter(hwnd):
    """Presses Enter if the window in front is `hwnd`: before the world is there, the engine gives it to the game as
    the pad's A (engine\\crates\\suspect-hle\\src\\modules\\gameinput.rs, host_menu_enter_pressed)."""
    if not to_front(hwnd):
        return False
    user.keybd_event(0x0D, 0x1C, 0, 0)
    time.sleep(0.15)
    user.keybd_event(0x0D, 0x1C, 2, 0)
    return True


class Page:
    """The engine's state page (SUSPECT_QA_REMOTE, engine\\crates\\suspect-gpu\\src\\qa_remote.rs), read only."""
    SIZE = 4096
    # Name: where it is in the page, and its type.
    FIELDS = {
        "present_seq": (0x30, "Q"), "screen": (0x40, "I"), "flags": (0x44, "I"), "hwnd": (0x48, "Q"),
        "render_w": (0x58, "I"), "render_h": (0x5C, "I"), "prewarm_made": (0x60, "I"), "prewarm_of": (0x64, "I"),
        "draws": (0x80, "I"), "dropped": (0x84, "I"), "making": (0x88, "I"), "upscaler": (0x90, "I"), "scale": (0x94, "f"),
        "shown_per_frame": (0xA0, "I"), "vram_mib": (0xB0, "f"), "vram_budget_mib": (0xB4, "f"), "ram_mib": (0xBC, "f"),
        "route_phase": (0x110, "I"), "zone": (0x114, "I"), "adherence": (0x118, "I"),
    }
    FOCUSED, IN_WORLD, MENU, PREWARM = 1, 2, 8, 32

    def __init__(self, name):
        self.name, self.view = name, None

    def read(self):
        """The state now as a dict, or None while there is none."""
        if not self.view:
            handle = kernel.OpenFileMappingW(4, False, self.name)
            if not handle:
                return None
            self.view = kernel.MapViewOfFile(handle, 4, 0, 0, self.SIZE)
            kernel.CloseHandle(handle)
            if not self.view:
                return None
        for _ in range(50):
            data = ctypes.string_at(self.view, self.SIZE)
            seq, = struct.unpack_from("<Q", data, 0x10)
            # The engine makes the number odd while it writes: the same even one before and after is a whole page.
            if seq and not seq & 1 and ctypes.string_at(self.view + 0x10, 8) == data[0x10:0x18]:
                if struct.unpack_from("<II", data, 4) != (1, self.SIZE):
                    return None
                return {k: struct.unpack_from("<" + t, data, at)[0] for k, (at, t) in self.FIELDS.items()}
            time.sleep(0.001)
        return None

    def close(self):
        if self.view:
            kernel.UnmapViewOfFile(self.view)
            self.view = None
