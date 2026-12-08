#!/usr/bin/env python3
"""Compare the embedded Windows icon groups with the committed ICO frames."""

import ctypes
from pathlib import Path
import struct
import sys

SIZES = {16, 20, 24, 32, 48, 64, 128, 256}
GROUP_ICON, ICON = 14, 3


def frames(path):
    data = path.read_bytes()
    reserved, kind, count = struct.unpack_from("<HHH", data)
    assert (reserved, kind) == (0, 1)
    result = {}
    for i in range(count):
        w, h, _, _, planes, bits, size, offset = struct.unpack_from("<BBBBHHII", data, 6 + 16 * i)
        assert w == h and planes == 1 and bits == 32
        assert offset >= 6 + 16 * count and offset + size <= len(data)
        result[w or 256] = data[offset:offset + size]
    assert set(result) == SIZES and count == len(SIZES)
    return result


def verify(binary, group, expected):
    api = ctypes.WinDLL("kernel32", use_last_error=True)
    pointer = ctypes.c_void_p
    signatures = {
        "LoadLibraryExW": ([ctypes.c_wchar_p, pointer, ctypes.c_uint], pointer),
        "FindResourceW": ([pointer, pointer, pointer], pointer),
        "LoadResource": ([pointer, pointer], pointer),
        "SizeofResource": ([pointer, pointer], ctypes.c_uint),
        "LockResource": ([pointer], pointer),
        "FreeLibrary": ([pointer], ctypes.c_int),
    }
    for name, (arguments, result) in signatures.items():
        function = getattr(api, name)
        function.argtypes, function.restype = arguments, result

    # Load as data, so a 64-bit Python can inspect the 32-bit DLL without running it.
    module = api.LoadLibraryExW(str(binary.resolve()), None, 2)
    if not module:
        raise ctypes.WinError(ctypes.get_last_error())

    def resource(name, kind):
        info = api.FindResourceW(module, name, kind)
        if not info:
            raise OSError(f"{binary.name}: missing resource {kind}/{name}")
        blob = api.LockResource(api.LoadResource(module, info))
        return ctypes.string_at(blob, api.SizeofResource(module, info))

    try:
        table = resource(group, GROUP_ICON)
        assert struct.unpack_from("<HHH", table) == (0, 1, len(expected))
        actual = {}
        for i in range(len(expected)):
            width, height, _, _, planes, bits, size, name = struct.unpack_from(
                "<BBBBHHIH", table, 6 + 14 * i
            )
            data = resource(name, ICON)
            assert width == height and planes == 1 and bits == 32 and size == len(data)
            actual[width or 256] = data
        assert actual == expected, f"{binary.name}: icon group {group} differs from its ICO"
    finally:
        api.FreeLibrary(module)
    print(f"{binary.name}: icon group {group} verified ({len(expected)} frames)")


if __name__ == "__main__":
    verify(Path(sys.argv[1]), int(sys.argv[2]), frames(Path(sys.argv[3])))
