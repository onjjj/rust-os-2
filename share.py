"""Обмен текстовыми файлами через последовательный порт QEMU."""

import os
import shlex
from pathlib import Path
import stat
import subprocess
import sys
import tempfile
import re


def read_text(path):
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    with os.fdopen(fd, "rb") as file:
        if not stat.S_ISREG(os.fstat(file.fileno()).st_mode):
            raise ValueError("Expected regular file")
        data = file.read(1025)
    if len(data) > 1024:
        raise ValueError("File too large")
    data.decode("utf-8")
    return data


def exchange(directory, request):
    operation, name, *fields = request.split(maxsplit=3)
    if not re.fullmatch(rb"[A-Za-z0-9._-]{1,72}", name) or name in (b".", b".."):
        raise ValueError("Invalid name")
    path = directory / name.decode("ascii")
    if operation == b"list" and name == b"_" and not fields:
        names = sorted(
            item.name for item in directory.iterdir()
            if re.fullmatch(r"[A-Za-z0-9._-]{1,72}", item.name)
            and not item.is_symlink() and item.is_file()
        )
        data = "\n".join(names).encode("ascii")
        if len(data) > 1024:
            data = data[:1000].rsplit(b"\n", 1)[0] + b"\n... more files"
        return b"O" + len(data).to_bytes(2, "little") + data
    if operation == b"import" and not fields:
        data = read_text(path)
        return b"O" + len(data).to_bytes(2, "little") + data
    if operation == b"touch" and not fields:
        if path.is_symlink() or (path.exists() and not path.is_file()):
            raise ValueError("Expected regular file")
        with os.fdopen(os.open(path, os.O_WRONLY | os.O_CREAT | os.O_NOFOLLOW | os.O_NONBLOCK, 0o644), "wb"):
            pass
        return b"O"
    if operation in (b"export", b"append") and 1 <= len(fields) <= 2:
        data = bytes.fromhex(fields[1].decode("ascii")) if len(fields) == 2 else b""
        if len(data) != int(fields[0]):
            raise ValueError("Invalid size")
        if path.is_symlink() or (path.exists() and not path.is_file()):
            raise ValueError("Expected regular file")
        if operation == b"append":
            try:
                data = read_text(path) + data
            except FileNotFoundError:
                pass
        if len(data) > 1024:
            raise ValueError("File too large")
        data.decode("utf-8")
        with tempfile.NamedTemporaryFile(dir=directory, delete=False) as file:
            temporary = Path(file.name)
            try:
                file.write(data)
                file.close()
                temporary.replace(path)
            finally:
                temporary.unlink(missing_ok=True)
        return b"O"
    raise ValueError("Invalid request")


def run(qemu_args):
    directory = Path("shared")
    directory.mkdir(exist_ok=True)
    if directory.is_symlink():
        raise SystemExit("shared must be a local directory")
    print(f"Shared folder: {directory.resolve()}", flush=True)
    with subprocess.Popen(qemu_args, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as qemu:
        try:
            for line in qemu.stdout:
                if not line.startswith(b"RUSTFS "):
                    sys.stdout.buffer.write(line)
                    sys.stdout.buffer.flush()
                    continue
                try:
                    reply = exchange(directory, line[7:].strip())
                except (ValueError, OSError):
                    reply = b"E"
                qemu.stdin.write(reply)
                qemu.stdin.flush()
        finally:
            if qemu.poll() is None:
                qemu.terminate()
        return qemu.wait()


def main():
    with tempfile.TemporaryDirectory(prefix="rust-os-ram-") as temp:
        path = Path(temp) / "mailbox"
        with path.open("wb") as file:
            file.write(b"RUSTMEM1")
            file.truncate(2 * 1024 * 1024)
        print(f"Shared RAM: {shlex.quote(str(path))}", flush=True)
        args = [
            "-machine", "pc,nvdimm=on", "-m", "128M,slots=1,maxmem=256M",
            "-object", f"memory-backend-file,id=mailbox,size=2M,share=on,mem-path={path}",
            "-device", "nvdimm,memdev=mailbox,addr=0x100000000",
        ]
        return run(sys.argv[1:] + args)


if __name__ == "__main__":
    sys.exit(main())
