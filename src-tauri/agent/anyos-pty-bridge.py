#!/usr/bin/env python3
"""Resizable PTY bridge for the AnyOS terminal.

Runs inside the Linux machine as the login user, over a plain SSH channel with
no remote TTY. It allocates a real PTY, starts a login shell on it, copies PTY
output to stdout, and accepts framed input and resize events on stdin:

  D <u32 big-endian length> <bytes>   keyboard input for the shell
  R <u16 cols> <u16 rows>             resize the PTY (sends SIGWINCH)

Only the Python standard library is used.
"""

import errno
import fcntl
import os
import pty
import select
import struct
import sys
import termios


def clamp(value, low, high):
    return max(low, min(high, value))


def main():
    try:
        cols = clamp(int(sys.argv[1]), 20, 400)
        rows = clamp(int(sys.argv[2]), 5, 200)
    except (IndexError, ValueError):
        cols, rows = 100, 30

    pid, fd = pty.fork()
    if pid == 0:
        os.environ["TERM"] = "xterm-256color"
        os.environ["COLORTERM"] = "truecolor"
        try:
            os.execvp("bash", ["bash", "-l"])
        except OSError:
            os.execvp("sh", ["sh", "-l"])

    def set_size(c, r):
        try:
            fcntl.ioctl(
                fd,
                termios.TIOCSWINSZ,
                struct.pack("HHHH", clamp(r, 5, 200), clamp(c, 20, 400), 0, 0),
            )
        except OSError:
            pass

    set_size(cols, rows)
    inbuf = bytearray()
    stdin_open = True

    try:
        while True:
            watched = [fd] + ([0] if stdin_open else [])
            try:
                readable, _, _ = select.select(watched, [], [])
            except InterruptedError:
                continue

            if fd in readable:
                try:
                    data = os.read(fd, 65536)
                except OSError as exc:
                    if exc.errno == errno.EIO:
                        data = b""
                    else:
                        raise
                if not data:
                    break
                view = memoryview(data)
                while view:
                    try:
                        written = os.write(1, view)
                    except BrokenPipeError:
                        return 0
                    except InterruptedError:
                        continue
                    view = view[written:]

            if stdin_open and 0 in readable:
                try:
                    chunk = os.read(0, 65536)
                except OSError:
                    chunk = b""
                if not chunk:
                    stdin_open = False
                    # The host went away: closing the master hangs up the shell.
                    break
                inbuf.extend(chunk)
                while inbuf:
                    kind = inbuf[0]
                    if kind == 68:  # 'D' - input bytes
                        if len(inbuf) < 5:
                            break
                        length = int.from_bytes(inbuf[1:5], "big")
                        if len(inbuf) < 5 + length:
                            break
                        payload = bytes(inbuf[5 : 5 + length])
                        del inbuf[: 5 + length]
                        sent = 0
                        while sent < len(payload):
                            try:
                                sent += os.write(fd, payload[sent:])
                            except InterruptedError:
                                continue
                            except OSError:
                                break
                    elif kind == 82:  # 'R' - resize
                        if len(inbuf) < 5:
                            break
                        c = int.from_bytes(inbuf[1:3], "big")
                        r = int.from_bytes(inbuf[3:5], "big")
                        del inbuf[:5]
                        set_size(c, r)
                    else:
                        # Unknown frame: discard one byte and resynchronise.
                        del inbuf[:1]
    finally:
        try:
            os.close(fd)
        except OSError:
            pass

    try:
        _, status = os.waitpid(pid, 0)
        if os.WIFEXITED(status):
            return os.WEXITSTATUS(status)
    except ChildProcessError:
        pass
    return 0


if __name__ == "__main__":
    sys.exit(main())
